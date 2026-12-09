//! # Forward
//!
//! Passing a request one level down, for layers.

use core::{future::Future, net::SocketAddr, time::Duration};

use crate::{
    buffer::{HostBuffers, ReadBufferFull},
    env::EnvGet,
    fs::{
        dir::{FsDirCreate, FsDirRead, FsDirRemove, FsDirSync},
        file::{
            FsFileCopy, FsFileRead, FsFileReadRange, FsFileRemove, FsFileSync, FsFileTruncate,
            FsFileWrite, FsFileWriteRange,
        },
        path::{FsPathCanonicalize, FsPathMeta, FsPathRename},
    },
    io::Io,
    net::{
        Handle, NetClose, NetError, NetRead, NetWrite, ReadView,
        connect::{NetConnect, NetOpen},
        datagram::{NetBind, NetSendTo},
        tls::{NetTlsAccept, NetTlsUpgrade},
        wait::{NetWait, NetWake, NetWoken},
    },
    notify::NotifySend,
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

/// Moves the bytes below into the layer's own buffer, those already unread
/// first, without a read.
///
/// As many as the layer's buffer grows to hold, the rest waiting below; full,
/// the inner read gets [`NetError::BufferFull`]. The bytes leave the buffer
/// below for good, so the layer's lives as long as the stream.
impl Forward for NetRead {
    async fn forward<V, W, B>(io: Io<V>, ask: Self::Params, mut answer: Answer<'_, W, B>)
    where
        V: Yields<Self>,
        W: Yields<Self>,
        B: HostBuffers,
    {
        let handle = ask.handle;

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
/// An empty view records the end of the stream; fails only when not a byte
/// fits. An empty spare slice counts as full, so a buffer breaking the
/// contract of [`HostBuffers::spare`] cannot loop on ends of stream.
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

/// Upgrades below through [`Io::tls_upgrade`], as asked.
///
/// Refused while bytes wait unread below, which the coroutine asking it
/// never saw: it sees the layer's buffer only.
impl Forward for NetTlsUpgrade {
    async fn forward<V, W, B>(io: Io<V>, ask: Self::Params, answer: Answer<'_, W, B>)
    where
        V: Yields<Self>,
        W: Yields<Self>,
        B: HostBuffers,
    {
        let reply = io.tls_upgrade(ask.handle, ask.host, ask.alpn).await;
        answer.reply(W::reply(reply));
    }
}

/// Accepts below through [`Io::tls_accept`], as asked, refused as a
/// forwarded upgrade.
impl Forward for NetTlsAccept {
    async fn forward<V, W, B>(io: Io<V>, ask: Self::Params, answer: Answer<'_, W, B>)
    where
        V: Yields<Self>,
        W: Yields<Self>,
        B: HostBuffers,
    {
        let reply = io.tls_accept(ask.handle, ask.alpn).await;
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
    NetOpen,
    EnvGet,
    NotifySend,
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

/// Waits below, bytes unread there ending it at once, unseen by the host.
///
/// A stream's bytes move up as for a read. A datagram moves whole, or is
/// dropped and the inner wait failed with [`NetError::BufferFull`]. A
/// deadline or a notification goes up as is.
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
