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

/// Puts a view in the vocabulary's reply sum.
type ReadReply<V> = for<'b> fn(ReadView<'b>) -> <V as Vocab>::Reply<'b>;

/// Puts a view, and what the host recorded with it, in the vocabulary's
/// reply sum.
pub(crate) type ViewedReply<V> = for<'b> fn(Viewed, ReadView<'b>) -> <V as Vocab>::Reply<'b>;

fn read_reply<'b, V: Yields<NetRead>>(view: ReadView<'b>) -> V::Reply<'b> {
    V::reply(Ok(view))
}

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
    /// Nothing asked yet, or the coroutine completed.
    Nothing,
    /// A request handed to the host, unanswered.
    Asked,
    Reply(V::Reply<'static>),
    Read(Handle, ReadReply<V>),
    Viewed(Viewed, ViewedReply<V>),
    Peek(Handle),
    /// A wait the pump answers with the unread bytes of a stream.
    Unread(Handle),
}

/// A [`Driver`] plus the host's read buffers and the reply in waiting.
///
/// [`Pump::resume`] runs the coroutine to its next request, handed with the
/// [`Answer`] that answers it, and gives `None` once done, the output waiting
/// in [`Pump::output`]. A request owns its data: the host may keep it, and
/// answer it later through [`Pump::answer`].
///
/// The future may be unsized (`dyn Future`), so a pump runs coroutines of
/// several types behind one pointer type.
pub struct Pump<'f, V: Vocab, F: Future + ?Sized, B: HostBuffers> {
    driver: Driver<'f, V, F>,
    buffers: B,
    pending: Pending<V>,
    output: Option<F::Output>,
}

impl<'f, V, F, B> Pump<'f, V, F, B>
where
    V: Vocab,
    F: Future + ?Sized,
    B: HostBuffers,
{
    /// Wraps a pinned future and the buffers its reads go to.
    ///
    /// Bytes the coroutine leaves unread stay in `buffers`: lend them
    /// (`&mut`) so they reach the next coroutine on the same streams.
    pub fn new(future: Pin<&'f mut F>, buffers: B) -> Self {
        Self {
            driver: Driver::new(future),
            buffers,
            pending: Pending::Nothing,
            output: None,
        }
    }

    /// Hands the last answer over and runs to the next request, returned
    /// with its [`Answer`]; `None` once completed.
    ///
    /// Peeks never reach the host: the pump lends its own buffer and
    /// resumes. A peek falling back on a read reaches it as that read, only
    /// when nothing is unread and the stream did not end. A wait reaches it
    /// only when none of its handles holds unread bytes.
    pub fn resume(&mut self) -> Option<(V::Yield, Answer<'_, V, B>)> {
        let Self {
            driver,
            buffers,
            pending,
            output,
        } = self;

        loop {
            let state = match mem::replace(pending, Pending::Nothing) {
                Pending::Nothing | Pending::Asked => driver.resume(None),
                Pending::Reply(reply) => driver.resume(Some(reply)),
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
                Pending::Unread(handle) => {
                    let state = driver.wake(handle, buffers.view(handle));
                    buffers.consume(handle);
                    state
                }
            };

            match state {
                CoroutineState::Peeking(handle) => *pending = Pending::Peek(handle),
                CoroutineState::PeekingOr(handle, read) => {
                    let view = buffers.view(handle);

                    if view.data().is_empty() && !view.eof() {
                        *pending = Pending::Asked;
                        return Some((read(handle), Answer { buffers, pending }));
                    }

                    *pending = Pending::Peek(handle);
                }
                CoroutineState::Yielded(ask) => {
                    let unread = V::unread_handles(&ask)
                        .iter()
                        .copied()
                        .find(|handle| !buffers.view(*handle).data().is_empty());

                    match unread {
                        Some(handle) => *pending = Pending::Unread(handle),
                        None => {
                            *pending = Pending::Asked;
                            return Some((ask, Answer { buffers, pending }));
                        }
                    }
                }
                CoroutineState::Complete(done) => {
                    *output = Some(done);
                    return None;
                }
            }
        }
    }

    /// The answer of the request the last resume returned, while it is
    /// unanswered: a host keeping the request answers it later, after
    /// resuming other pumps.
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

    /// The output, once [`Self::resume`] returned `None`.
    pub fn output(&mut self) -> F::Output {
        self.output.take().expect("coroutine still running")
    }

    /// The read buffers.
    pub fn buffers(&mut self) -> &mut B {
        &mut self.buffers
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
/// Read into [`Self::spare`] then call [`Self::filled`] (or
/// [`Self::received`], [`Self::streamed`] for a wait), or [`Self::reply`],
/// or [`Self::fail`] a network request. Each consumes the answer, so a
/// request gets one answer at most. Dropped unanswered, it comes back from
/// [`Pump::answer`] until answered; resuming before makes the pump panic.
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
        *self.pending = Pending::Read(handle, read_reply::<V>);
    }

    /// Answers the request with the bytes `viewed.handle`'s buffer already
    /// recorded, the reply built from its view at the next resume.
    pub(crate) fn viewed(self, viewed: Viewed, reply: ViewedReply<V>) {
        *self.pending = Pending::Viewed(viewed, reply);
    }

    /// Answers `handle`'s read with the bytes its buffer already recorded,
    /// for a forwarded read filling it in several steps.
    pub(crate) fn read(self, handle: Handle)
    where
        V: Yields<NetRead>,
    {
        *self.pending = Pending::Read(handle, read_reply::<V>);
    }

    /// Records the answer.
    pub fn reply(self, reply: V::Reply<'static>) {
        *self.pending = Pending::Reply(reply);
    }

    /// Records the failure of the request, a network one.
    pub fn fail<Q: NetFallible>(self, err: NetError)
    where
        V: Yields<Q>,
    {
        *self.pending = Pending::Reply(V::reply(Q::fail(err)));
    }

    /// The read buffers.
    pub fn buffers(&mut self) -> &mut B {
        self.buffers
    }
}
