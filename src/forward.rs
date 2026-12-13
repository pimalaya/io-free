//! # Forward
//!
//! Passing a request one level down, for layers.

use core::future::Future;

use crate::{
    buffer::{Handle, HostBuffers, ReadBufferFull, ReadView},
    io::Io,
    pump::Answer,
    vocab::{Request, Vocab, Yields},
};

/// A request a layer can pass one level down.
///
/// The `forward` method `vocab!` generates on a request sum goes through
/// it. A forward may ask several requests below (a peek, then a read) and
/// answers the layer's own pump once.
pub trait Forward: Request + Sized {
    /// Asks `r#yield` one level down with `io`, and hands the reply over to
    /// `answer`, the layer's own pump.
    fn forward<V, W, B>(
        io: Io<V>,
        ask: Self::Params,
        answer: Answer<'_, W, B>,
    ) -> impl Future<Output = ()>
    where
        V: Yields<Self>,
        W: Yields<Self>,
        B: HostBuffers;
}

/// Forwards `r#yield`, a request whose reply owns its data: the reply goes up
/// as is.
///
/// The whole body of [`Forward::forward`] for such a request, such as a
/// protocol's own events.
pub async fn owned<Q, T, V, W, B>(io: Io<V>, ask: Q::Params, answer: Answer<'_, W, B>)
where
    Q: for<'r> Request<Output<'r> = T>,
    V: Yields<Q>,
    W: Yields<Q>,
    B: HostBuffers,
{
    let reply = io.r#yield::<Q, _, _>(ask, |reply| reply).await;
    answer.reply(W::reply(reply));
}

/// Copies what `view` holds below into `answer`'s buffer for `handle`, as far
/// as it grows, the rest left unread below: the core of a forwarded read.
///
/// An empty view records the end of the stream; fails only when not a byte
/// fits. An empty spare slice counts as full, so a buffer breaking the
/// contract of [`HostBuffers::spare`] cannot loop on ends of stream.
pub fn copy<W: Vocab, B: HostBuffers>(
    view: &mut ReadView<'_>,
    handle: Handle,
    answer: &mut Answer<'_, W, B>,
) -> Result<(), ReadBufferFull> {
    if view.data().is_empty() {
        answer.buffers().filled(handle, 0);
        return Ok(());
    }

    let mut copied = false;

    while !view.data().is_empty() {
        let data = view.data();

        let spare = match answer.spare(handle) {
            Ok(spare) if !spare.is_empty() => spare,
            _ if copied => break,
            Ok(_) => {
                let held = answer.buffers().view(handle).data().len();
                return Err(ReadBufferFull(held));
            }
            Err(full) => return Err(full),
        };

        let n = data.len().min(spare.len());
        spare[..n].copy_from_slice(&data[..n]);
        view.consume(n);
        answer.buffers().filled(handle, n);
        copied = true;
    }

    Ok(())
}

/// A vocabulary able to pass `Q` down: [`Forward`] seen from the vocabulary.
///
/// So `forward` needs no bound on the request itself: a request without
/// [`Forward`] leaves it uncallable, not broken.
pub trait Forwards<Q: Request>: Yields<Q> {
    /// Asks `r#yield` one level down and hands the reply over to `answer`.
    fn forward<W, B>(
        io: Io<Self>,
        ask: Q::Params,
        answer: Answer<'_, W, B>,
    ) -> impl Future<Output = ()>
    where
        W: Yields<Q>,
        B: HostBuffers;
}

impl<V: Yields<Q>, Q: Forward> Forwards<Q> for V {
    fn forward<W, B>(
        io: Io<V>,
        ask: Q::Params,
        answer: Answer<'_, W, B>,
    ) -> impl Future<Output = ()>
    where
        W: Yields<Q>,
        B: HostBuffers,
    {
        Q::forward(io, ask, answer)
    }
}

/// A vocabulary whose every request a layer can pass down to `V`.
///
/// `vocab!` implements it wherever the generated `forward` method is
/// callable, so a layer forwarding everything is written once, generic
/// over the vocabulary it runs.
pub trait Relay<V: Vocab>: Vocab {
    /// Asks `r#yield` one level down with `io`, the reply to `answer`.
    fn forward<B: HostBuffers>(
        ask: Self::Yield,
        io: Io<V>,
        answer: Answer<'_, Self, B>,
    ) -> impl Future<Output = ()>;
}
