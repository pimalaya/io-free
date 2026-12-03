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
}

/// A [`Driver`] plus the host's read buffers and the reply in waiting.
///
/// The host only reads into [`Pump::spare`] or answers. [`Pump::resume`]
/// gives `None` once done, the output waiting in [`Pump::output`]. A yield
/// owns its data: the host may keep it across calls.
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
    pub fn new(future: Pin<&'f mut F>, buffers: B) -> Self {
        Self {
            driver: Driver::new(future),
            buffers,
            pending: Pending::Nothing,
            output: None,
        }
    }

    /// Hands the reply over, runs to the next request; `None` once completed.
    pub fn resume(&mut self) -> Option<V::Yield> {
        self.step().map(|(ask, _)| ask)
    }

    /// Like [`Self::resume`], plus the [`Answer`], so both go to one function.
    pub fn step(&mut self) -> Option<(V::Yield, Answer<'_, V, B>)> {
        let Self {
            driver,
            buffers,
            pending,
            output,
        } = self;

        let state = match mem::replace(pending, Pending::Nothing) {
            Pending::Nothing => driver.resume(None),
            Pending::Reply(reply) => driver.resume(Some(reply)),
            Pending::Read(handle, reply) => {
                let state = driver.resume(Some(reply(buffers.view(handle))));
                buffers.consume(handle);
                state
            }
        };

        match state {
            CoroutineState::Yielded(ask) => Some((ask, Answer { buffers, pending })),
            CoroutineState::Complete(done) => {
                *output = Some(done);
                None
            }
        }
    }

    /// The free space to read `handle`'s bytes into.
    ///
    /// Fails once its unread bytes reach the buffer's limit.
    pub fn spare(&mut self, handle: Handle) -> Result<&mut [u8], ReadBufferFull> {
        self.buffers.spare(handle)
    }

    /// Records `n` bytes read, the answer to `handle`'s read.
    pub fn filled(&mut self, handle: Handle, n: usize)
    where
        V: Yields<NetRead>,
    {
        self.buffers.filled(handle, n);
        self.pending = Pending::Read(handle, read_reply::<V>);
    }

    /// Records the answer to the last request.
    pub fn answer(&mut self, reply: V::Reply<'static>) {
        self.pending = Pending::Reply(reply);
    }

    /// Records the failure of the last request, a network one.
    pub fn fail<Q: NetFallible>(&mut self, err: NetError)
    where
        V: Yields<Q>,
    {
        self.pending = Pending::Reply(V::reply(Q::fail(err)));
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

/// The means to answer the request [`Pump::step`] returned with it.
///
/// Read into [`Self::spare`] then call [`Self::filled`], [`Self::reply`], or
/// [`Self::fail`] a network request.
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
