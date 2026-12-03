//! # Forward
//!
//! Passing a request one level down, for layers.

use crate::{
    buffer::HostBuffers,
    net::{Handle, NetClose, NetConnect, NetError, NetRead, NetTlsUpgrade, NetWrite, ReadView},
    process::ProcessExec,
    pump::Answer,
    time::{TimeNow, TimeSleep},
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
    fn key(ask: &Self::Ask) -> Self::Key;

    /// Hands `reply`, the answer from below, over to `answer`.
    fn pass<V, B>(key: Self::Key, reply: Self::Reply<'_>, answer: Answer<'_, V, B>)
    where
        V: Yields<Self>,
        B: HostBuffers;
}

/// Copies the bytes read below into the layer's own buffer.
///
/// As many as it has room for: the rest waits below for the next read. With
/// the layer's buffer full, the inner read gets [`NetError::BufferFull`].
impl Forward for NetRead {
    type Key = Handle;

    fn key((handle, _): &Self::Ask) -> Handle {
        *handle
    }

    fn pass<V, B>(
        handle: Handle,
        reply: Result<ReadView<'_>, NetError>,
        mut answer: Answer<'_, V, B>,
    ) where
        V: Yields<Self>,
        B: HostBuffers,
    {
        let mut view = match reply {
            Ok(view) => view,
            Err(err) => return answer.fail::<NetRead>(err),
        };

        let data = view.data();

        let spare = match answer.spare(handle) {
            Ok(spare) => spare,
            Err(err) => return answer.fail::<NetRead>(err.into()),
        };

        let n = data.len().min(spare.len());
        spare[..n].copy_from_slice(&data[..n]);
        view.consume(n);
        answer.filled(handle, n);
    }
}

/// Forgets the layer's own buffer of the closed stream.
impl Forward for NetClose {
    type Key = Handle;

    fn key(handle: &Handle) -> Handle {
        *handle
    }

    fn pass<V, B>(handle: Handle, reply: Result<(), NetError>, mut answer: Answer<'_, V, B>)
    where
        V: Yields<Self>,
        B: HostBuffers,
    {
        answer.buffers().remove(handle);
        answer.reply(V::reply(reply));
    }
}

/// Requests whose reply owns its data: it goes up as is.
macro_rules! forward_owned {
    ($($q:ty),* $(,)?) => {
        $(
            impl Forward for $q {
                type Key = ();

                fn key(_: &Self::Ask) {}

                fn pass<V, B>(_: (), reply: Self::Reply<'_>, answer: Answer<'_, V, B>)
                where
                    V: Yields<Self>,
                    B: HostBuffers,
                {
                    answer.reply(V::reply(reply));
                }
            }
        )*
    };
}

forward_owned!(
    NetWrite,
    NetConnect,
    NetTlsUpgrade,
    ProcessExec,
    TimeNow,
    TimeSleep
);

/// A vocabulary able to pass `Q` down: [`Forward`] seen from the vocabulary.
///
/// So `forward` needs no bound on the request itself: a request without
/// [`Forward`] leaves it uncallable, not broken.
pub trait Forwards<Q: Request>: Yields<Q> {
    /// What the reply needs of the request.
    type Key: Send;

    /// Takes the key off the request.
    fn key(ask: &Q::Ask) -> Self::Key;

    /// Hands `reply`, the answer from below, over to `answer`.
    fn pass<W, B>(key: Self::Key, reply: Q::Reply<'_>, answer: Answer<'_, W, B>)
    where
        W: Yields<Q>,
        B: HostBuffers;
}

impl<V: Yields<Q>, Q: Forward> Forwards<Q> for V {
    type Key = Q::Key;

    fn key(ask: &Q::Ask) -> Q::Key {
        Q::key(ask)
    }

    fn pass<W, B>(key: Q::Key, reply: Q::Reply<'_>, answer: Answer<'_, W, B>)
    where
        W: Yields<Q>,
        B: HostBuffers,
    {
        Q::pass(key, reply, answer)
    }
}
