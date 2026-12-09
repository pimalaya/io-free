//! # Pump
//!
//! A driver plus the host's read buffers and the reply in waiting.

use core::{future::Future, mem, net::SocketAddr, pin::Pin, time::Duration};

use crate::{
    buffer::{HostBuffers, ReadBufferFull},
    driver::{CoroutineState, Driver},
    net::{Handle, NetError, NetFallible, NetOutOfStep, NetRead, NetTooManyStreams, ReadView},
    vocab::{Vocab, Yields},
};

/// Puts a view in the vocabulary's output sum.
type ReadOutput<V> = for<'b> fn(ReadView<'b>) -> <V as Vocab>::Output<'b>;

/// Puts a view, and what the host recorded with it, in the vocabulary's
/// output sum.
pub(crate) type ViewedOutput<V> = for<'b> fn(Viewed, ReadView<'b>) -> <V as Vocab>::Output<'b>;

/// What a host recorded with the bytes it read for a request answered
/// from a buffer's view at the next resume (a wait's).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Viewed {
    /// The handle whose buffer holds the bytes.
    pub(crate) handle: Handle,
    /// The peer of one message (a datagram): what the coroutine leaves of
    /// it is dropped once it has seen it. `None` for a stream's bytes.
    pub(crate) from: Option<SocketAddr>,
    /// The host's clock when the bytes came.
    pub(crate) now: Option<Duration>,
}

enum Pending<V: Vocab> {
    /// Nothing asked yet.
    Nothing,
    /// The coroutine completed.
    Done,
    /// A request handed to the host, unanswered.
    Asked,
    Output(V::Output<'static>),
    Read(Handle, ReadOutput<V>),
    Viewed(Viewed, ViewedOutput<V>),
    Peek(Handle),
    /// A peek on a stream out of step, lent no byte: those held belong to
    /// the run dropped before.
    Withheld,
    /// A wait the pump answers with the unread bytes of a stream.
    Unread(Handle),
}

/// Where a resume left the coroutine: at a request yielded to the host, or
/// complete with its output.
///
/// ```rust,ignore
/// let output = loop {
///     match pump.resume() {
///         PumpState::Yielded { request, answer } => match request {
///             AppYield::Exec(cmd) => answer.reply(AppOutput::Exec(run(cmd))),
///         },
///         PumpState::Complete(output) => break output,
///     }
/// };
/// ```
pub enum PumpState<'p, V: Vocab, B, T> {
    /// The coroutine yielded a request, which `answer` answers.
    Yielded {
        /// The request, owning its data.
        request: V::Yield,
        /// What answers it.
        answer: Answer<'p, V, B>,
    },
    /// The coroutine completed with its output: resuming it again panics.
    Complete(T),
}

/// A [`Driver`] plus the host's read buffers and the reply in waiting.
///
/// A request owns its data: the host may keep it, and answer it later
/// through [`Pump::answer`]. The future may be unsized (`dyn Future`), so a
/// pump runs coroutines of several types behind one pointer type.
pub struct Pump<'f, V: Vocab, F: Future + ?Sized, B: HostBuffers> {
    driver: Driver<'f, V, F>,
    buffers: B,
    pending: Pending<V>,
    /// The open streams the run touched: dropped mid-run, it marks them.
    touched: Touched,
    /// Resumed and not complete: dropped so, it marks what it touched.
    running: bool,
}

/// The most open streams one run touches at once: past it, a request on
/// another stream fails with [`NetTooManyStreams`] until the run closes one.
pub const RUN_STREAMS: usize = 8;

/// The open streams a run touched, held inline: tracking allocates nothing.
struct Touched {
    len: u8,
    handles: [Handle; RUN_STREAMS],
}

impl Touched {
    const fn new() -> Self {
        Self {
            len: 0,
            handles: [Handle(0); RUN_STREAMS],
        }
    }

    fn as_slice(&self) -> &[Handle] {
        &self.handles[..self.len as usize]
    }

    /// Records `handle`, failing when full.
    fn insert(&mut self, handle: Handle) -> Result<(), NetError> {
        if self.as_slice().contains(&handle) {
            return Ok(());
        }

        if self.len as usize == RUN_STREAMS {
            return Err(NetError::failed(NetTooManyStreams));
        }

        self.handles[self.len as usize] = handle;
        self.len += 1;
        Ok(())
    }

    /// Forgets a stream the run closes.
    fn remove(&mut self, handle: Handle) {
        if let Some(i) = self.as_slice().iter().position(|h| *h == handle) {
            self.len -= 1;
            self.handles[i] = self.handles[self.len as usize];
        }
    }

    /// Records every handle of a request, refused when one is out of step
    /// or past [`RUN_STREAMS`].
    fn touch<B: HostBuffers>(&mut self, buffers: &B, handles: &[Handle]) -> Result<(), NetError> {
        if handles.iter().any(|handle| buffers.out_of_step(*handle)) {
            return Err(NetError::failed(NetOutOfStep));
        }

        handles.iter().try_for_each(|handle| self.insert(*handle))
    }
}

impl<'f, V, F, B> Pump<'f, V, F, B>
where
    V: Vocab,
    F: Future + ?Sized,
    B: HostBuffers,
{
    /// Wraps a pinned future and the buffers its reads go to, lent (`&mut`)
    /// so unread bytes reach the next coroutine on the same streams.
    ///
    /// A request on a stream out of step ([`HostBuffers::out_of_step`])
    /// fails with [`NetError::Failed`] unseen by the host, a peek on it is
    /// lent no byte; a close and requests on other streams go through.
    /// Nested in a live pump's answer, it runs as usual: marks come from
    /// dropped pumps only.
    pub fn new(future: Pin<&'f mut F>, buffers: B) -> Self {
        Self {
            driver: Driver::new(future),
            buffers,
            pending: Pending::Nothing,
            touched: Touched::new(),
            running: false,
        }
    }

    /// Hands the last answer over and runs to the next request, yielded
    /// with its [`Answer`], or to the coroutine's output.
    ///
    /// Peeks never reach the host, a peek-or-read only as its read when
    /// nothing is unread, a wait only when none of its handles holds bytes.
    pub fn resume(&mut self) -> PumpState<'_, V, B, F::Output> {
        let Self {
            driver,
            buffers,
            pending,
            touched,
            running,
        } = self;

        *running = true;

        loop {
            let state = match mem::replace(pending, Pending::Nothing) {
                Pending::Done => panic!("resumed after completion"),
                Pending::Nothing | Pending::Asked => driver.resume(None),
                Pending::Output(reply) => driver.resume(Some(reply)),
                Pending::Read(handle, reply) => {
                    let state = driver.resume(Some(reply(buffers.view(handle))));
                    buffers.consume(handle);
                    state
                }
                Pending::Viewed(viewed, reply) => {
                    let handle = viewed.handle;
                    let state = driver.resume(Some(reply(viewed, buffers.view(handle))));

                    match viewed.from {
                        Some(_) => drain(buffers, handle),
                        None => buffers.consume(handle),
                    }

                    state
                }
                Pending::Peek(handle) => {
                    let state = driver.lend(buffers.view(handle));
                    buffers.consume(handle);
                    state
                }
                Pending::Withheld => {
                    let mut consumed = 0;
                    driver.lend(ReadView::new(&[], false, &mut consumed))
                }
                Pending::Unread(handle) => {
                    let state = driver.wake(handle, buffers.view(handle));
                    buffers.consume(handle);
                    state
                }
            };

            match state {
                CoroutineState::Peeking(handle) => {
                    *pending = match touched.touch(&*buffers, &[handle]) {
                        Ok(()) => Pending::Peek(handle),
                        Err(_) => Pending::Withheld,
                    };
                }
                CoroutineState::PeekingOr(handle, read) => {
                    if let Err(err) = touched.touch(&*buffers, &[handle]) {
                        *pending = match V::refuse(&read(handle), err) {
                            Some(reply) => Pending::Output(reply),
                            None => Pending::Withheld,
                        };

                        continue;
                    }

                    let view = buffers.view(handle);

                    if view.data().is_empty() && !view.eof() {
                        *pending = Pending::Asked;
                        let answer = Answer { buffers, pending };
                        return PumpState::Yielded {
                            request: read(handle),
                            answer,
                        };
                    }

                    *pending = Pending::Peek(handle);
                }
                CoroutineState::Yielded(request) => {
                    let touch = match V::closes(&request) {
                        Some(handle) => {
                            touched.remove(handle);
                            Ok(())
                        }
                        None => touched.touch(&*buffers, V::handles(&request)),
                    };

                    if let Some(reply) = touch.err().and_then(|err| V::refuse(&request, err)) {
                        *pending = Pending::Output(reply);
                        continue;
                    }

                    let unread = V::unread_handles(&request)
                        .iter()
                        .copied()
                        .find(|handle| !buffers.view(*handle).data().is_empty());

                    match unread {
                        Some(handle) => *pending = Pending::Unread(handle),
                        None => {
                            *pending = Pending::Asked;
                            let answer = Answer { buffers, pending };
                            return PumpState::Yielded { request, answer };
                        }
                    }
                }
                CoroutineState::Complete(output) => {
                    *pending = Pending::Done;
                    *running = false;
                    return PumpState::Complete(output);
                }
            }
        }
    }

    /// The answer of the last request while it is unanswered, for a host
    /// answering it after resuming other pumps.
    ///
    /// `None` before the first request, once answered and once completed,
    /// so a request still gets one answer at most.
    pub fn answer(&mut self) -> Option<Answer<'_, V, B>> {
        match self.pending {
            Pending::Asked => Some(Answer {
                buffers: &mut self.buffers,
                pending: &mut self.pending,
            }),
            _ => None,
        }
    }

    /// The read buffers.
    pub fn buffers(&mut self) -> &mut B {
        &mut self.buffers
    }
}

/// A pump dropped mid-run (a timeout, an early return, a panic) marks the
/// open streams its run touched out of step: a reply of its command may
/// still be on them, buffered or not even sent yet.
impl<V, F, B> Drop for Pump<'_, V, F, B>
where
    V: Vocab,
    F: Future + ?Sized,
    B: HostBuffers,
{
    fn drop(&mut self) {
        if self.running {
            for handle in self.touched.as_slice() {
                self.buffers.mark_out_of_step(*handle);
            }
        }
    }
}

/// Drops whatever is left of a message (a datagram), consumed or not: the
/// next one starts alone.
///
/// One consume, so the buffer is compacted or shrunk once: the new view
/// forgets what the coroutine's consumed, and consumes it all.
pub(crate) fn drain<B: HostBuffers>(buffers: &mut B, handle: Handle) {
    let mut view = buffers.view(handle);
    let left = view.data().len();
    view.consume(left);
    buffers.consume(handle);
}

/// The means to answer the request [`Pump::resume`] returned with it, once.
///
/// Read into [`Self::spare`] then [`Self::filled`] ([`Self::received`] or
/// [`Self::streamed`] for a wait), or [`Self::reply`], or [`Self::fail`].
/// Dropped unanswered, it comes back from [`Pump::answer`].
#[must_use = "an unanswered request makes the next resume panic"]
pub struct Answer<'p, V: Vocab, B> {
    buffers: &'p mut B,
    pending: &'p mut Pending<V>,
}

impl<V: Vocab, B: HostBuffers> Answer<'_, V, B> {
    /// The free space to read `handle`'s bytes into.
    ///
    /// Fails once its unread bytes reach the buffer's limit. For a datagram
    /// socket, the buffer is empty before each datagram, so the space is the
    /// buffer's whole capacity: give it room for the largest datagram.
    pub fn spare(&mut self, handle: Handle) -> Result<&mut [u8], ReadBufferFull> {
        self.buffers.spare(handle)
    }

    /// Records `n` bytes read, the answer to `handle`'s read.
    pub fn filled(self, handle: Handle, n: usize)
    where
        V: Yields<NetRead>,
    {
        self.buffers.filled(handle, n);
        *self.pending = Pending::Read(handle, read_output::<V>);
    }

    /// Answers the request with the bytes `viewed.handle`'s buffer already
    /// recorded, the reply built from its view at the next resume.
    pub(crate) fn viewed(self, viewed: Viewed, reply: ViewedOutput<V>) {
        *self.pending = Pending::Viewed(viewed, reply);
    }

    /// Answers `handle`'s read with the bytes its buffer already recorded,
    /// for a forwarded read filling it in several steps.
    pub(crate) fn read(self, handle: Handle)
    where
        V: Yields<NetRead>,
    {
        *self.pending = Pending::Read(handle, read_output::<V>);
    }

    /// Records the answer.
    pub fn reply(self, reply: V::Output<'static>) {
        *self.pending = Pending::Output(reply);
    }

    /// Records the failure of the request, a network one.
    pub fn fail<Q: NetFallible>(self, err: NetError)
    where
        V: Yields<Q>,
    {
        *self.pending = Pending::Output(V::reply(Q::fail(err)));
    }

    /// The read buffers.
    pub fn buffers(&mut self) -> &mut B {
        self.buffers
    }
}

/// Puts a read's view in the vocabulary's output sum.
fn read_output<'b, V: Yields<NetRead>>(view: ReadView<'b>) -> V::Output<'b> {
    V::reply(Ok(view))
}
