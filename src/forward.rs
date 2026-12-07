//! # Forward
//!
//! Passing a request one level down, for layers.

use core::{future::Future, net::SocketAddr, time::Duration};

use crate::{
    buffer::{HostBuffers, ReadBufferFull},
    datagram::{NetBind, NetSendTo, NetWait, NetWake, NetWoken},
    fs::{
        FsDirCreate, FsDirRead, FsDirRemove, FsDirSync, FsFileCopy, FsFileRead, FsFileReadRange,
        FsFileRemove, FsFileSync, FsFileTruncate, FsFileWrite, FsFileWriteRange,
        FsPathCanonicalize, FsPathMeta, FsPathRename,
    },
    io::Io,
    net::{
        Handle, NetClose, NetConnect, NetError, NetRead, NetTlsAccept, NetTlsUpgrade, NetWrite,
        ReadView,
    },
    process::ProcessExec,
    pump::{self, Answer},
    random::RandomBytes,
    time::{TimeNow, TimeSleep},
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

/// Moves the bytes below into the layer's own buffer.
///
/// The bytes already unread below come first, without a read: a peer
/// having sent them is never waited on. As many as the layer's buffer
/// takes, growing it up to its limit; the rest waits below for the next
/// read. With the layer's buffer full, the inner read gets
/// [`NetError::BufferFull`].
///
/// The bytes moved up leave the buffer below for good: the layer's buffer
/// must live as long as the stream, lent to its pump, or the bytes its
/// coroutine left unread die with it.
impl Forward for NetRead {
    async fn forward<V, W, B>(io: Io<V>, ask: Self::Params, mut answer: Answer<'_, W, B>)
    where
        V: Yields<Self>,
        W: Yields<Self>,
        B: HostBuffers,
    {
        let (handle, _) = ask;

        let unread = io.peek(handle, |mut view| {
            match view.data().is_empty() && !view.eof() {
                true => None,
                false => Some(copy(&mut view, handle, &mut answer)),
            }
        });

        let copied = match unread.await {
            Some(copied) => copied,
            None => {
                let then = |reply: Result<ReadView<'_>, NetError>| {
                    reply.map(|mut view| copy(&mut view, handle, &mut answer))
                };

                match io.r#yield::<NetRead, _, _>(ask, then).await {
                    Ok(copied) => copied,
                    Err(err) => return answer.fail::<NetRead>(err),
                }
            }
        };

        match copied {
            Ok(()) => answer.read(handle),
            Err(full) => answer.fail::<NetRead>(full.into()),
        }
    }
}

/// Copies what `view` holds into `answer`'s buffer, as far as it grows.
///
/// An empty view records the end of the stream. Fails only when not a
/// byte fits. An empty spare slice, which [`HostBuffers::spare`] never
/// gives, counts as a full buffer, so a buffer breaking that contract
/// cannot make the loop record an end of the stream forever.
fn copy<W: Vocab, B: HostBuffers>(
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

/// Upgrades below through [`Io::tls_upgrade`], refused while bytes wait
/// unread there: the coroutine asking it sees the layer's buffer only. The
/// certificate name and the ALPN protocols go down as asked.
impl Forward for NetTlsUpgrade {
    async fn forward<V, W, B>(io: Io<V>, ask: Self::Params, answer: Answer<'_, W, B>)
    where
        V: Yields<Self>,
        W: Yields<Self>,
        B: HostBuffers,
    {
        let (handle, host, alpn) = ask;
        let reply = io.tls_upgrade(handle, host, alpn).await;
        answer.reply(W::reply(reply));
    }
}

/// Accepts below through [`Io::tls_accept`], refused while bytes wait
/// unread there, as a forwarded upgrade. The ALPN protocols go down as
/// asked.
impl Forward for NetTlsAccept {
    async fn forward<V, W, B>(io: Io<V>, ask: Self::Params, answer: Answer<'_, W, B>)
    where
        V: Yields<Self>,
        W: Yields<Self>,
        B: HostBuffers,
    {
        let (handle, alpn) = ask;
        let reply = io.tls_accept(handle, alpn).await;
        answer.reply(W::reply(reply));
    }
}

/// Forgets the layer's own buffer of the closed stream.
impl Forward for NetClose {
    async fn forward<V, W, B>(io: Io<V>, handle: Handle, mut answer: Answer<'_, W, B>)
    where
        V: Yields<Self>,
        W: Yields<Self>,
        B: HostBuffers,
    {
        let reply = io.close(handle).await;
        answer.buffers().remove(handle);
        answer.reply(W::reply(reply));
    }
}

/// Requests whose reply owns its data: it goes up as is.
macro_rules! forward_owned {
    ($($q:ty),* $(,)?) => {
        $(
            impl Forward for $q {
                fn forward<V, W, B>(
                    io: Io<V>,
                    ask: Self::Params,
                    answer: Answer<'_, W, B>,
                ) -> impl Future<Output = ()>
                where
                    V: Yields<Self>,
                    W: Yields<Self>,
                    B: HostBuffers,
                {
                    owned::<Self, _, _, _, _>(io, ask, answer)
                }
            }
        )*
    };
}

forward_owned!(
    NetWrite,
    NetConnect,
    ProcessExec,
    TimeNow,
    TimeSleep,
    RandomBytes,
    NetBind,
    NetSendTo,
    FsFileRead,
    FsFileWrite,
    FsFileReadRange,
    FsFileWriteRange,
    FsFileTruncate,
    FsFileRemove,
    FsFileCopy,
    FsFileSync,
    FsDirRead,
    FsDirCreate,
    FsDirRemove,
    FsDirSync,
    FsPathRename,
    FsPathMeta,
    FsPathCanonicalize,
);

/// Waits below. A stream's bytes are moved into the layer's buffer as for a
/// forwarded read, as many as it takes, the rest waiting below; a datagram
/// is moved whole, or dropped and the inner wait failed with
/// [`NetError::BufferFull`] when the layer's buffer cannot hold it. A
/// deadline or a notification goes up as is.
///
/// Bytes already unread below end the wait there, unseen by the host, as
/// they would for the coroutine below.
impl Forward for NetWait {
    async fn forward<V, W, B>(io: Io<V>, ask: Self::Params, mut answer: Answer<'_, W, B>)
    where
        V: Yields<Self>,
        W: Yields<Self>,
        B: HostBuffers,
    {
        let then = |wake: NetWake<'_>| {
            let now = wake.now;

            match wake.woken {
                NetWoken::Datagram {
                    handle,
                    from,
                    mut view,
                } => {
                    let copied = copy(&mut view, handle, &mut answer).and_then(|()| {
                        match view.data().is_empty() {
                            true => Ok(()),
                            false => {
                                let held = answer.buffers().view(handle).data().len();
                                Err(ReadBufferFull(held))
                            }
                        }
                    });

                    Woke::Bytes(handle, Some(from), now, copied)
                }
                NetWoken::Bytes { handle, mut view } => {
                    let copied = copy(&mut view, handle, &mut answer);
                    Woke::Bytes(handle, None, now, copied)
                }
                NetWoken::Deadline => Woke::Owned(NetWake {
                    now,
                    woken: NetWoken::Deadline,
                }),
                NetWoken::Notified => Woke::Owned(NetWake {
                    now,
                    woken: NetWoken::Notified,
                }),
            }
        };

        match io.wait(ask, then).await {
            Err(err) => answer.fail::<NetWait>(err),
            Ok(Woke::Owned(wake)) => answer.reply(W::reply(Ok(wake))),
            Ok(Woke::Bytes(handle, from, now, Ok(()))) => answer.woken(handle, from, now),
            Ok(Woke::Bytes(handle, from, _, Err(full))) => {
                if from.is_some() {
                    pump::drain(answer.buffers(), handle);
                }

                answer.fail::<NetWait>(full.into())
            }
        }
    }
}

/// What a forwarded wait brought up.
enum Woke {
    /// Bytes moved into the layer's buffer: the handle, the peer of a
    /// datagram, the host's clock and whether they all fit.
    Bytes(
        Handle,
        Option<SocketAddr>,
        Option<Duration>,
        Result<(), ReadBufferFull>,
    ),
    /// A wake holding no bytes.
    Owned(NetWake<'static>),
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
