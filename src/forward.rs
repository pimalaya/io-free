//! # Forward
//!
//! Passing a request one level down, for layers.

use crate::{
    buffer::{HostBuffers, ReadBufferFull},
    net::{Handle, NetClose, NetConnect, NetRead, NetTlsUpgrade, NetWrite, ReadView},
    process::ProcessExec,
    pump::Answer,
    vocab::{Request, Yields},
};

/// A request a layer can pass one level down untouched.
///
/// The `forward` method `vocab!` generates on a request sum asks it below,
/// then hands the reply over to the layer's own pump.
pub trait Forward: Request + Sized {
    /// What the reply needs of the request, such as a read's handle.
    type Key: Send;

    /// Takes the key off the request.
    fn key(ask: &Self::Ask<'_>) -> Self::Key;

    /// Hands `reply`, the answer from below, over to `answer`.
    ///
    /// Fails when the layer's own buffer is full.
    fn pass<V, B>(
        key: Self::Key,
        reply: Self::Reply<'_>,
        answer: Answer<'_, V, B>,
    ) -> Result<(), ReadBufferFull>
    where
        V: Yields<Self>,
        B: HostBuffers;
}

/// Copies the bytes read below into the layer's own buffer.
///
/// As many as it has room for: the rest waits below for the next read.
impl Forward for NetRead {
    type Key = Handle;

    fn key(handle: &Handle) -> Handle {
        *handle
    }

    fn pass<V, B>(
        handle: Handle,
        mut reply: ReadView<'_>,
        mut answer: Answer<'_, V, B>,
    ) -> Result<(), ReadBufferFull>
    where
        V: Yields<Self>,
        B: HostBuffers,
    {
        let data = reply.data();
        let spare = answer.spare(handle)?;
        let n = data.len().min(spare.len());
        spare[..n].copy_from_slice(&data[..n]);
        reply.consume(n);
        answer.filled(handle, n);
        Ok(())
    }
}

/// Requests whose reply owns its data: it goes up as is.
macro_rules! forward_owned {
    ($($q:ty),* $(,)?) => {
        $(
            impl Forward for $q {
                type Key = ();

                fn key(_: &Self::Ask<'_>) {}

                fn pass<V, B>(
                    _: (),
                    reply: Self::Reply<'_>,
                    answer: Answer<'_, V, B>,
                ) -> Result<(), ReadBufferFull>
                where
                    V: Yields<Self>,
                    B: HostBuffers,
                {
                    answer.reply(V::reply(reply));
                    Ok(())
                }
            }
        )*
    };
}

forward_owned!(NetWrite, NetConnect, NetTlsUpgrade, NetClose, ProcessExec);

/// A vocabulary able to pass `Q` down: [`Forward`] seen from the vocabulary.
///
/// So `forward` needs no bound on the request itself: a request without
/// [`Forward`] leaves it uncallable, not broken.
pub trait Forwards<Q: Request>: Yields<Q> {
    /// What the reply needs of the request.
    type Key: Send;

    /// Takes the key off the request.
    fn key(ask: &Q::Ask<'_>) -> Self::Key;

    /// Hands `reply`, the answer from below, over to `answer`.
    fn pass<W, B>(
        key: Self::Key,
        reply: Q::Reply<'_>,
        answer: Answer<'_, W, B>,
    ) -> Result<(), ReadBufferFull>
    where
        W: Yields<Q>,
        B: HostBuffers;
}

impl<V: Yields<Q>, Q: Forward> Forwards<Q> for V {
    type Key = Q::Key;

    fn key(ask: &Q::Ask<'_>) -> Q::Key {
        Q::key(ask)
    }

    fn pass<W, B>(
        key: Q::Key,
        reply: Q::Reply<'_>,
        answer: Answer<'_, W, B>,
    ) -> Result<(), ReadBufferFull>
    where
        W: Yields<Q>,
        B: HostBuffers,
    {
        Q::pass(key, reply, answer)
    }
}
