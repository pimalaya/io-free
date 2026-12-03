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

use crate::vocab::{Request, Vocab, Yields};

/// What a driven coroutine yields at each resume.
#[derive(Debug)]
pub enum CoroutineState<Y, R> {
    /// Intermediate yield; the caller reacts and resumes.
    Yielded(Y),
    /// Terminal yield; by convention `R = Result<Output, Error>`.
    Complete(R),
}

enum SlotState<V: Vocab> {
    Empty,
    Asked(V::Yield<'static>),
    Answered(V::Reply<'static>),
}

/// The slot of one poll.
///
/// Its first two fields, written before the poll and only read during it,
/// come first whatever `V`, so that `slot_of` can check them before trusting
/// the rest.
#[repr(C)]
struct Slot<V: Vocab> {
    vocab: TypeId,
    /// The address of the polling context, the only one opening the slot.
    owner: *const (),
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
/// no longer than its poll, so it points to a live slot. The slot's first two
/// fields, written before the poll and only read since, form no reference over
/// it when read raw, whichever thread reads them.
///
/// The `Sync` waker may reach another thread or context during the poll, but
/// the context `Driver::resume` polls with is neither `Send` nor `Sync`: polled
/// with it, the caller runs inside that poll, on its thread, and its `'c`
/// borrow keeps a second access out until this one ends.
fn slot_of<'c, V: Vocab>(cx: &'c mut Context<'_>) -> &'c mut SlotState<V> {
    let here = &raw const *cx as *const ();
    let waker = cx.waker();
    assert!(ptr::eq(waker.vtable(), &VTABLE), "polled outside a Driver");
    let data = waker.data() as *mut Slot<V>;

    // SAFETY: a live slot, its read-only fields read raw (see above).
    let (vocab, owner) = unsafe { ((*data).vocab, (*data).owner) };
    assert!(ptr::eq(owner, here), "polled outside a Driver");
    assert!(vocab == TypeId::of::<V>(), "polled by another vocabulary");

    // SAFETY: inside the poll of `Driver::resume`, on its thread (above).
    unsafe { &mut (*data).state }
}

/// The leaf future of a yielded request.
///
/// Its first poll yields the request, its second hands the reply to `then`.
pub struct Ask<'a, V: Vocab, Q: Request, F> {
    ask: Option<Q::Ask<'a>>,
    then: Option<F>,
    vocab: PhantomData<fn() -> V>,
}

impl<'a, V: Vocab, Q: Request, F> Ask<'a, V, Q, F> {
    /// Prepares the request, for `Io` and `vocab!`'s `forward` methods only.
    #[doc(hidden)]
    pub fn new(ask: Q::Ask<'a>, then: F) -> Self {
        Self {
            ask: Some(ask),
            then: Some(then),
            vocab: PhantomData,
        }
    }
}

/// Nothing is pinned: the request and closure move out, never polled in place.
impl<V: Vocab, Q: Request, F> Unpin for Ask<'_, V, Q, F> {}

impl<'a, V, Q, F, T> Future for Ask<'a, V, Q, F>
where
    V: Yields<Q>,
    Q: Request,
    F: for<'r> FnOnce(Q::Reply<'r>) -> T,
{
    type Output = T;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<T> {
        let this = Pin::get_mut(self);
        let state = slot_of::<V>(cx);

        if let Some(ask) = this.ask.take() {
            assert!(matches!(state, SlotState::Empty), "two requests in flight");
            let ask = <V as Yields<Q>>::wrap(ask);
            // SAFETY: handed out by `resume` under its `&mut self` borrow.
            *state = SlotState::Asked(unsafe { relife(ask) });
            return Poll::Pending;
        }

        let SlotState::Answered(reply) = mem::replace(state, SlotState::Empty) else {
            panic!("resumed without a reply");
        };

        let reply = <V as Yields<Q>>::unwrap(reply).expect("reply of another kind");
        let then = this.then.take().expect("polled after completion");
        Poll::Ready(then(reply))
    }
}

/// Any future over a vocabulary, seen as a classic coroutine.
///
/// The caller pins the future (`core::pin::pin!`), so nothing is allocated.
pub struct Driver<'f, V: Vocab, F: Future> {
    future: Pin<&'f mut F>,
    vocab: PhantomData<fn() -> V>,
}

impl<'f, V: Vocab, F: Future> Driver<'f, V, F> {
    /// Wraps a pinned future.
    pub fn new(future: Pin<&'f mut F>) -> Self {
        Self {
            future,
            vocab: PhantomData,
        }
    }

    /// Runs the future to its next request.
    ///
    /// The yield borrows the coroutine until the next call; the reply may
    /// borrow the host for this call only.
    pub fn resume<'d, 'r>(
        &'d mut self,
        reply: Option<V::Reply<'r>>,
    ) -> CoroutineState<V::Yield<'d>, F::Output> {
        let state = match reply {
            None => SlotState::Empty,
            // SAFETY: consumed during the poll below, or dropped after it.
            Some(reply) => SlotState::Answered(unsafe { relife(reply) }),
        };

        let mut slot = Slot::<V> {
            vocab: TypeId::of::<V>(),
            owner: ptr::null(),
            state,
        };

        let data = &raw mut slot;
        // SAFETY: the vtable functions are no-ops; only `slot_of` reads.
        let waker = unsafe { Waker::new(data as *const (), &VTABLE) };
        let mut cx = Context::from_waker(&waker);
        // SAFETY: `data` points to `slot`, alive, no reference over it.
        unsafe { (*data).owner = &raw const cx as *const () };
        let poll = self.future.as_mut().poll(&mut cx);

        match (poll, slot.state) {
            (Poll::Ready(output), SlotState::Empty) => CoroutineState::Complete(output),
            (Poll::Pending, SlotState::Asked(ask)) => {
                // SAFETY: it borrows the pinned future, frozen during 'd.
                CoroutineState::Yielded(unsafe { relife(ask) })
            }
            (Poll::Pending, SlotState::Empty) => {
                panic!("pending without a request: a foreign future")
            }
            (_, SlotState::Answered(_)) => panic!("a reply was never read"),
            (Poll::Ready(_), SlotState::Asked(_)) => panic!("completed with a request in flight"),
        }
    }
}
