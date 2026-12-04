//! # Pump
//!
//! A driver plus the host's read buffers and the reply in waiting.

use core::{future::Future, mem, pin::Pin};

use crate::{
    buffer::{HostBuffers, ReadBufferFull},
    driver::{CoroutineState, Driver},
    net::{Handle, NetError, NetFallible, NetRead, ReadView},
    vocab::{Vocab, Yields},
};

/// Puts a view in the vocabulary's reply sum.
type ReadReply<V> = for<'b> fn(ReadView<'b>) -> <V as Vocab>::Reply<'b>;

fn read_reply<'b, V: Yields<NetRead>>(view: ReadView<'b>) -> V::Reply<'b> {
    V::reply(Ok(view))
}

enum Pending<V: Vocab> {
    Nothing,
    Reply(V::Reply<'static>),
    Read(Handle, ReadReply<V>),
    Peek(Handle),
}

/// A [`Driver`] plus the host's read buffers and the reply in waiting.
///
/// [`Pump::resume`] runs the coroutine to its next request, handed with the
/// [`Answer`] that answers it, and gives `None` once done, the output waiting
/// in [`Pump::output`]. A request owns its data: the host may keep it.
pub struct Pump<'f, V: Vocab, F: Future, B: HostBuffers> {
    driver: Driver<'f, V, F>,
    buffers: B,
    pending: Pending<V>,
    output: Option<F::Output>,
}

impl<'f, V, F, B> Pump<'f, V, F, B>
where
    V: Vocab,
    F: Future,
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
    /// when nothing is unread and the stream did not end.
    pub fn resume(&mut self) -> Option<(V::Yield, Answer<'_, V, B>)> {
        let Self {
            driver,
            buffers,
            pending,
            output,
        } = self;

        loop {
            let state = match mem::replace(pending, Pending::Nothing) {
                Pending::Nothing => driver.resume(None),
                Pending::Reply(reply) => driver.resume(Some(reply)),
                Pending::Read(handle, reply) => {
                    let state = driver.resume(Some(reply(buffers.view(handle))));
                    buffers.consume(handle);
                    state
                }
                Pending::Peek(handle) => {
                    let state = driver.lend(buffers.view(handle));
                    buffers.consume(handle);
                    state
                }
            };

            match state {
                CoroutineState::Peeking(handle) => *pending = Pending::Peek(handle),
                CoroutineState::PeekingOr(handle, read) => {
                    let view = buffers.view(handle);

                    if view.data().is_empty() && !view.eof() {
                        return Some((read(handle), Answer { buffers, pending }));
                    }

                    *pending = Pending::Peek(handle);
                }
                CoroutineState::Yielded(ask) => return Some((ask, Answer { buffers, pending })),
                CoroutineState::Complete(done) => {
                    *output = Some(done);
                    return None;
                }
            }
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

/// The means to answer the request [`Pump::resume`] returned with it, once.
///
/// Read into [`Self::spare`] then call [`Self::filled`], or [`Self::reply`],
/// or [`Self::fail`] a network request. Each consumes the answer, so a
/// request gets one answer at most; dropping it unanswered makes the next
/// resume panic.
#[must_use = "an unanswered request makes the next resume panic"]
pub struct Answer<'p, V: Vocab, B> {
    buffers: &'p mut B,
    pending: &'p mut Pending<V>,
}

impl<V: Vocab, B: HostBuffers> Answer<'_, V, B> {
    /// The free space to read `handle`'s bytes into.
    ///
    /// Fails once its unread bytes reach the buffer's limit.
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
