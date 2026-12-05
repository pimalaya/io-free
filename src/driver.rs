//! # Driver
//!
//! Polls a future over a vocabulary, its requests and replies passing through
//! a slot the waker leads to. Every `unsafe` of the crate lives here.

use core::{
    any::TypeId,
    future::Future,
    marker::PhantomData,
    mem::{self, ManuallyDrop},
    pin::Pin,
    ptr,
    task::{Context, Poll, RawWaker, RawWakerVTable, Waker},
};

use crate::{
    net::{Handle, NetError, NetRead, ReadView},
    vocab::{Request, Vocab, Yields},
};

/// What a driven coroutine yields at each resume.
#[derive(Debug)]
pub enum CoroutineState<Y, R> {
    /// Intermediate yield; the caller reacts and resumes.
    ///
    /// A request whose handles ([`Vocab::unread_handles`]) hold unread
    /// bytes, such as a wait, the caller answers itself with
    /// [`Driver::wake`], the first such handle in order.
    Yielded(Y),
    /// The coroutine peeks at the unread bytes of a stream: the caller
    /// lends them with [`Driver::lend`], reading none.
    Peeking(Handle),
    /// The coroutine peeks at the unread bytes of a stream, or reads it
    /// when there are none: the caller lends them with [`Driver::lend`] when
    /// some are unread or the stream ended, else answers with
    /// [`Driver::resume`] the read the function builds from the handle.
    ///
    /// The read is built only when needed, so that this state stays as
    /// small as the others.
    PeekingOr(Handle, fn(Handle) -> Y),
    /// Terminal yield; by convention `R = Result<Output, Error>`.
    Complete(R),
}

enum SlotState<V: Vocab> {
    Empty,
    Asked(V::Yield),
    Answered(V::Output<'static>),
    Peeked(Handle),
    PeekedOr(Handle, fn(Handle) -> V::Yield),
    Lent(ReadView<'static>),
    Unread(Handle, ReadView<'static>),
}

/// What `slot_of` checks before trusting a slot, the same whatever `V`.
///
/// Written before the poll and only read during it. It is read through a
/// pointer of its own type: a slot of another vocabulary may be aligned less
/// than `Slot<V>`, never less than its header.
#[repr(C)]
struct Header {
    vocab: TypeId,
    /// The address of the polling context, the only one opening the slot.
    owner: *const (),
}

/// The slot of one poll, its header first whatever `V`.
#[repr(C)]
struct Slot<V: Vocab> {
    header: Header,
    state: SlotState<V>,
}

/// Moves a value into the same type under another lifetime.
///
/// # Safety
///
/// `A` and `B` must be one type differing by lifetimes only, and the
/// value must not be used once the shorter of them ended.
unsafe fn relife<A, B>(value: A) -> B {
    debug_assert_eq!(mem::size_of::<A>(), mem::size_of::<B>());
    let value = ManuallyDrop::new(value);
    // SAFETY: same type up to lifetimes, per the caller; read once.
    unsafe { ptr::read(&*value as *const A as *const B) }
}

/// A clone leads nowhere: it may outlive the poll, the slot may not.
fn waker_clone(_: *const ()) -> RawWaker {
    RawWaker::new(ptr::null(), &DEAD)
}

fn waker_noop(_: *const ()) {}

/// The vtable of the one waker `Driver::resume` builds per poll.
static VTABLE: RawWakerVTable =
    RawWakerVTable::new(waker_clone, waker_noop, waker_noop, waker_noop);

/// The vtable of its clones, which reach no slot.
static DEAD: RawWakerVTable = RawWakerVTable::new(waker_clone, waker_noop, waker_noop, waker_noop);

/// The state of the slot `cx` was built over.
///
/// Only `Driver::resume` builds a `VTABLE` waker (clones get `DEAD`), living
/// no longer than its poll, so it points to a live slot. The slot's header,
/// written before the poll and only read since, forms no reference over it
/// when read raw, whichever thread reads it. Nothing is read as `Slot<V>`
/// before the header proves the slot is one.
///
/// The `Sync` waker may reach another thread or context during the poll, but
/// the context `Driver::resume` polls with is neither `Send` nor `Sync`: polled
/// with it, the caller runs inside that poll, on its thread, and its `'c`
/// borrow keeps a second access out until this one ends.
fn slot_of<'c, V: Vocab>(cx: &'c mut Context<'_>) -> &'c mut SlotState<V> {
    let here = &raw const *cx as *const ();
    let waker = cx.waker();
    assert!(ptr::eq(waker.vtable(), &VTABLE), "polled outside a Driver");
    let header = waker.data() as *const Header;
    assert!(!header.is_null(), "polled outside a Driver");

    // SAFETY: a live slot, its read-only header read raw (see above).
    let (vocab, owner) = unsafe { ((*header).vocab, (*header).owner) };
    assert!(ptr::eq(owner, here), "polled outside a Driver");
    assert!(vocab == TypeId::of::<V>(), "polled by another vocabulary");

    let data = waker.data() as *mut Slot<V>;
    // SAFETY: inside the poll of `Driver::resume`, on its thread (above).
    unsafe { &mut (*data).state }
}

/// Puts a request in the empty slot; panics when one is in flight.
///
/// Assigned in the arm that found the slot empty, so the compiler drops
/// nothing: overwriting a slot of unknown state would run the drop of
/// every request kind at each request.
fn put<V: Vocab>(slot: &mut SlotState<V>, state: SlotState<V>) {
    match slot {
        SlotState::Empty => *slot = state,
        _ => panic!("two requests in flight"),
    }
}

/// The leaf future of a yielded request.
///
/// Its first poll yields the request, its second hands the reply to `then`.
pub struct Yielding<V: Vocab, Q: Request, F> {
    ask: Option<Q::Params>,
    then: Option<F>,
    vocab: PhantomData<fn() -> V>,
}

impl<V: Vocab, Q: Request, F> Yielding<V, Q, F> {
    /// Prepares the request, for `Io` and `vocab!`'s `forward` methods only.
    #[doc(hidden)]
    pub fn new(ask: Q::Params, then: F) -> Self {
        Self {
            ask: Some(ask),
            then: Some(then),
            vocab: PhantomData,
        }
    }
}

/// Nothing is pinned: the request and closure move out, never polled in place.
impl<V: Vocab, Q: Request, F> Unpin for Yielding<V, Q, F> {}

impl<V, Q, F, T> Future for Yielding<V, Q, F>
where
    V: Yields<Q>,
    Q: Request,
    F: for<'r> FnOnce(Q::Output<'r>) -> T,
{
    type Output = T;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<T> {
        let this = Pin::get_mut(self);
        let state = slot_of::<V>(cx);

        if let Some(ask) = this.ask.take() {
            put(state, SlotState::Asked(<V as Yields<Q>>::wrap(ask)));
            return Poll::Pending;
        }

        let reply = match mem::replace(state, SlotState::Empty) {
            SlotState::Answered(reply) => reply,
            state => unanswered::<V, Q>(state),
        };

        let reply = <V as Yields<Q>>::unwrap(reply).expect("reply of another kind");

        let then = this.then.take().expect("polled after completion");
        Poll::Ready(then(reply))
    }
}

/// The reply of a request the host did not answer: built from unread
/// bytes the pump lent ([`Request::wake`]), else a misuse.
///
/// Out of line and cold, so that the leaf of every request keeps the code
/// of a host's answer alone.
#[cold]
#[inline(never)]
fn unanswered<V: Yields<Q>, Q: Request>(state: SlotState<V>) -> V::Output<'static> {
    match state {
        SlotState::Unread(handle, view) => <V as Yields<Q>>::reply(Q::wake(handle, view)),
        SlotState::Answered(_) | SlotState::Lent(_) => panic!("reply of another kind"),
        _ => panic!("resumed without a reply"),
    }
}

/// The leaf future of a peek at a stream's unread bytes.
///
/// Its first poll asks to peek, its second hands the view to `then`. No host
/// sees it: the pump lends its own buffer.
pub struct Peek<V: Vocab, F> {
    handle: Option<Handle>,
    then: Option<F>,
    vocab: PhantomData<fn() -> V>,
}

impl<V: Vocab, F> Peek<V, F> {
    /// Prepares the peek, for `Io` only.
    #[doc(hidden)]
    pub fn new(handle: Handle, then: F) -> Self {
        Self {
            handle: Some(handle),
            then: Some(then),
            vocab: PhantomData,
        }
    }
}

/// Nothing is pinned: the closure moves out, never polled in place.
impl<V: Vocab, F> Unpin for Peek<V, F> {}

impl<V, F, T> Future for Peek<V, F>
where
    V: Vocab,
    F: for<'r> FnOnce(ReadView<'r>) -> T,
{
    type Output = T;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<T> {
        let this = Pin::get_mut(self);
        let state = slot_of::<V>(cx);

        if let Some(handle) = this.handle.take() {
            put(state, SlotState::Peeked(handle));
            return Poll::Pending;
        }

        let view = match mem::replace(state, SlotState::Empty) {
            SlotState::Lent(view) => view,
            SlotState::Answered(_) | SlotState::Unread(..) => panic!("reply of another kind"),
            _ => panic!("resumed without a reply"),
        };

        let then = this.then.take().expect("polled after completion");
        Poll::Ready(then(view))
    }
}

/// The leaf future of a peek at a stream's unread bytes, or of a read when
/// there are none.
///
/// Its first poll asks to peek or read, its second hands `then` the view the
/// pump lent or the reply of the read the host answered, whichever came.
pub struct PeekOrRead<V: Vocab, F> {
    handle: Option<Handle>,
    then: Option<F>,
    vocab: PhantomData<fn() -> V>,
}

impl<V: Vocab, F> PeekOrRead<V, F> {
    /// Prepares the peek and its read, with no timeout, for `Io` only.
    #[doc(hidden)]
    pub fn new(handle: Handle, then: F) -> Self {
        Self {
            handle: Some(handle),
            then: Some(then),
            vocab: PhantomData,
        }
    }
}

/// Nothing is pinned: the closure moves out, never polled in place.
impl<V: Vocab, F> Unpin for PeekOrRead<V, F> {}

/// The read a [`PeekOrRead`] falls back on, built only when it does.
fn read_of<V: Yields<NetRead>>(handle: Handle) -> V::Yield {
    V::wrap((handle, None))
}

impl<V, F, T> Future for PeekOrRead<V, F>
where
    V: Yields<NetRead>,
    F: for<'r> FnOnce(ReadView<'r>) -> T,
{
    type Output = Result<T, NetError>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this = Pin::get_mut(self);
        let state = slot_of::<V>(cx);

        if let Some(handle) = this.handle.take() {
            put(state, SlotState::PeekedOr(handle, read_of::<V>));
            return Poll::Pending;
        }

        let view = match mem::replace(state, SlotState::Empty) {
            SlotState::Lent(view) => Ok(view),
            SlotState::Answered(reply) => {
                <V as Yields<NetRead>>::unwrap(reply).expect("reply of another kind")
            }
            SlotState::Unread(..) => panic!("reply of another kind"),
            _ => panic!("resumed without a reply"),
        };

        let then = this.then.take().expect("polled after completion");
        Poll::Ready(view.map(then))
    }
}

/// Any future over a vocabulary, seen as a classic coroutine.
///
/// The caller pins the future (`core::pin::pin!`), so nothing is allocated.
pub struct Driver<'f, V: Vocab, F: Future + ?Sized> {
    future: Pin<&'f mut F>,
    vocab: PhantomData<fn() -> V>,
}

impl<'f, V: Vocab, F: Future + ?Sized> Driver<'f, V, F> {
    /// Wraps a pinned future.
    pub fn new(future: Pin<&'f mut F>) -> Self {
        Self {
            future,
            vocab: PhantomData,
        }
    }

    /// Runs the future to its next request.
    ///
    /// The yield owns its data; the reply may borrow the host for this call
    /// only.
    pub fn resume<'r>(
        &mut self,
        reply: Option<V::Output<'r>>,
    ) -> CoroutineState<V::Yield, F::Output> {
        let state = match reply {
            None => SlotState::Empty,
            // SAFETY: consumed during the poll below, or dropped after it.
            Some(reply) => SlotState::Answered(unsafe { relife(reply) }),
        };

        self.poll(state)
    }

    /// Lends the unread bytes the coroutine peeks at, and runs it to its
    /// next request.
    ///
    /// The view borrows the caller's buffer for this call only.
    pub fn lend<'r>(&mut self, view: ReadView<'r>) -> CoroutineState<V::Yield, F::Output> {
        self.lend_view(None, view)
    }

    /// Answers the request the coroutine yielded with the unread bytes of
    /// `handle`, one of its [`Vocab::unread_handles`], and runs the
    /// coroutine to its next request: the request builds its reply with
    /// [`Request::wake`].
    ///
    /// The view borrows the caller's buffer for this call only.
    pub fn wake<'r>(
        &mut self,
        handle: Handle,
        view: ReadView<'r>,
    ) -> CoroutineState<V::Yield, F::Output> {
        self.lend_view(Some(handle), view)
    }

    /// Lends `view` to a peek, or to the request asked with `handle`
    /// among its unread handles.
    fn lend_view<'r>(
        &mut self,
        handle: Option<Handle>,
        view: ReadView<'r>,
    ) -> CoroutineState<V::Yield, F::Output> {
        // SAFETY: consumed during the poll below, or dropped after it.
        let view = unsafe { relife::<ReadView<'r>, ReadView<'static>>(view) };

        self.poll(match handle {
            None => SlotState::Lent(view),
            Some(handle) => SlotState::Unread(handle, view),
        })
    }

    fn poll(&mut self, state: SlotState<V>) -> CoroutineState<V::Yield, F::Output> {
        let mut slot = Slot::<V> {
            header: Header {
                vocab: TypeId::of::<V>(),
                owner: ptr::null(),
            },
            state,
        };

        let data = &raw mut slot;
        // SAFETY: the vtable functions are no-ops; only `slot_of` reads.
        let waker = unsafe { Waker::new(data as *const (), &VTABLE) };
        let mut cx = Context::from_waker(&waker);
        // SAFETY: `data` points to `slot`, alive, no reference over it.
        unsafe { (*data).header.owner = &raw const cx as *const () };
        let poll = self.future.as_mut().poll(&mut cx);

        match (poll, slot.state) {
            (Poll::Ready(output), SlotState::Empty) => CoroutineState::Complete(output),
            (Poll::Pending, SlotState::Asked(ask)) => CoroutineState::Yielded(ask),
            (Poll::Pending, SlotState::Peeked(handle)) => CoroutineState::Peeking(handle),
            (Poll::Pending, SlotState::PeekedOr(handle, read)) => {
                CoroutineState::PeekingOr(handle, read)
            }
            (Poll::Pending, SlotState::Empty) => {
                panic!("pending without a request: a foreign future")
            }
            (_, SlotState::Answered(_) | SlotState::Lent(_) | SlotState::Unread(..)) => {
                panic!("a reply was never read")
            }
            (
                Poll::Ready(_),
                SlotState::Asked(_) | SlotState::Peeked(_) | SlotState::PeekedOr(..),
            ) => {
                panic!("completed with a request in flight")
            }
        }
    }
}
