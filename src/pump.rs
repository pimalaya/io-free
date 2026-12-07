//! # Pump
//!
//! A driver plus the host's read buffers and the reply in waiting.

use core::{future::Future, mem, net::SocketAddr, pin::Pin, time::Duration};

use crate::{
    buffer::{HostBuffers, ReadBufferFull},
    driver::{CoroutineState, Driver},
    net::{Handle, NetError, NetFallible, NetRead, ReadView},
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
    /// A peek on buffers out of step, lent no byte: those held belong to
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
    /// Started on buffers out of step: every stream request is refused.
    refused: bool,
    /// Resumed and not complete: dropped so, it leaves its buffers out of
    /// step.
    running: bool,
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
    /// On buffers out of step ([`HostBuffers::out_of_step`]), it fails every
    /// stream request with [`NetError::Failed`] unseen by the host, and lends
    /// no byte to peeks. Nested in a live pump's answer, it runs as usual.
    pub fn new(future: Pin<&'f mut F>, buffers: B) -> Self {
        let refused = buffers.out_of_step();

        Self {
            driver: Driver::new(future),
            buffers,
            pending: Pending::Nothing,
            refused,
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
            refused,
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
                CoroutineState::Peeking(_) if *refused => *pending = Pending::Withheld,
                CoroutineState::PeekingOr(handle, read) if *refused => {
                    *pending = match V::refuse(&read(handle)) {
                        Some(reply) => Pending::Output(reply),
                        None => Pending::Withheld,
                    };
                }
                CoroutineState::Yielded(request) if *refused => match V::refuse(&request) {
                    Some(reply) => *pending = Pending::Output(reply),
                    None => {
                        *pending = Pending::Asked;
                        let answer = Answer { buffers, pending };
                        return PumpState::Yielded { request, answer };
                    }
                },
                CoroutineState::Peeking(handle) => *pending = Pending::Peek(handle),
                CoroutineState::PeekingOr(handle, read) => {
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

/// A pump dropped mid-run (a timeout, an early return, a panic) marks its
/// buffers out of step: a reply of its command may still be on the stream.
impl<V, F, B> Drop for Pump<'_, V, F, B>
where
    V: Vocab,
    F: Future + ?Sized,
    B: HostBuffers,
{
    fn drop(&mut self) {
        if self.running {
            self.buffers.set_out_of_step(true);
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
