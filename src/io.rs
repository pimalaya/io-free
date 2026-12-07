//! # Io token
//!
//! The vocabulary token coroutines ask through.

use core::{future::Future, marker::PhantomData, mem, net::SocketAddr, time::Duration};

use alloc::{string::String, vec::Vec};

use crate::{
    datagram::{NetBind, NetSendTo, NetWait, NetWaitFor, NetWake},
    driver::{Peek, PeekOrRead, Yielding},
    net::{
        Handle, NetClose, NetConnect, NetConnectTo, NetEndpoint, NetError, NetProfile, NetRead,
        NetTlsAccept, NetTlsUpgrade, NetWrite, ReadView, TlsUpgradeUnread,
    },
    process::{ProcessCommand, ProcessExec, ProcessOutput},
    random::{RandomBytes, RandomError},
    time::{TimeInterrupted, TimeNow, TimeSleep},
    vocab::{Request, Vocab, Yields},
};

/// The most bytes one write request carries.
///
/// A write is copied into requests of at most this size, so that writing a
/// large message holds a bounded copy of it at a time.
pub const WRITE_CHUNK: usize = 64 * 1024;

/// The closure of a request whose reply is handed over as is.
pub type AsIs<T> = fn(T) -> T;

/// The reply of a bind: the socket's handle and its local address.
type BindOutput = Result<(Handle, SocketAddr), NetError>;

/// A zero-sized token carrying the vocabulary, so callers infer it.
pub struct Io<V>(PhantomData<fn() -> V>);

impl<V> Clone for Io<V> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<V> Copy for Io<V> {}

impl<V: Vocab> Default for Io<V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<V: Vocab> Io<V> {
    /// Creates the token.
    pub const fn new() -> Self {
        Self(PhantomData)
    }

    /// Asks `r#yield`; `then` sees the reply and returns what outlives it.
    ///
    /// The reply may borrow the host's buffers, hence the closure.
    pub fn r#yield<Q, F, T>(self, ask: Q::Params, then: F) -> Yielding<V, Q, F>
    where
        V: Yields<Q>,
        Q: Request,
        F: for<'r> FnOnce(Q::Output<'r>) -> T,
    {
        Yielding::new(ask, then)
    }

    /// Asks for more bytes.
    ///
    /// `then` sees every unread byte and says how many it consumed.
    pub fn read<F, T>(self, handle: Handle, then: F) -> impl Future<Output = Result<T, NetError>>
    where
        V: Yields<NetRead>,
        F: for<'r> FnOnce(ReadView<'r>) -> T,
    {
        self.read_ask(handle, None, then)
    }

    /// Asks for more bytes, failing with [`NetError::TimedOut`] when none
    /// came within `timeout`.
    ///
    /// A zero `timeout` reads only what is already there on the stream,
    /// failing with [`NetError::TimedOut`] at once otherwise: the host
    /// waits for no byte and arms no timer. Bytes an earlier read left
    /// unread in the buffer do not count, the host answering from the
    /// stream, not from the buffer it lent: a coroutine asking whether any
    /// byte is there [`Self::peek`]s first.
    pub fn read_timeout<F, T>(
        self,
        handle: Handle,
        timeout: Duration,
        then: F,
    ) -> impl Future<Output = Result<T, NetError>>
    where
        V: Yields<NetRead>,
        F: for<'r> FnOnce(ReadView<'r>) -> T,
    {
        self.read_ask(handle, Some(timeout), then)
    }

    /// Lends the unread bytes of a stream without reading any.
    ///
    /// No host sees it: the pump answers from its own buffer. `then` sees
    /// every unread byte and says how many it consumed, as for a read.
    pub fn peek<F, T>(self, handle: Handle, then: F) -> Peek<V, F>
    where
        F: for<'r> FnOnce(ReadView<'r>) -> T,
    {
        Peek::new(handle, then)
    }

    /// Reads until `then` returns something, seeing every unread byte each
    /// time.
    ///
    /// The bytes an earlier read left unread come first, without a read:
    /// a peer having nothing more to send is never waited on. With none, the
    /// first request is the read itself, so `then` first sees what it brought.
    /// Fails with [`NetError::Eof`] when the stream ends first.
    ///
    /// `then` sees the whole view again after every read, not only the new
    /// bytes. Work over the view (a scan for a message's end, a trace)
    /// resumes from an offset `then` keeps: redone from the start, it costs
    /// n²/k for a message of n bytes arriving k at a time.
    pub async fn read_until<F, T>(self, handle: Handle, mut then: F) -> Result<T, NetError>
    where
        V: Yields<NetRead>,
        F: for<'r> FnMut(ReadView<'r>) -> Option<T>,
    {
        let mut done = |view: ReadView<'_>| {
            let eof = view.eof();

            match then(view) {
                Some(done) => Some(Ok(done)),
                None if eof => Some(Err(NetError::Eof)),
                None => None,
            }
        };

        if let Some(done) = PeekOrRead::<V, _>::new(handle, &mut done).await? {
            return done;
        }

        loop {
            if let Some(done) = self.read(handle, &mut done).await? {
                return done;
            }
        }
    }

    fn read_ask<F, T>(
        self,
        handle: Handle,
        timeout: Option<Duration>,
        then: F,
    ) -> impl Future<Output = Result<T, NetError>>
    where
        V: Yields<NetRead>,
        F: for<'r> FnOnce(ReadView<'r>) -> T,
    {
        let then = move |reply: Result<ReadView<'_>, NetError>| reply.map(then);
        Yielding::<V, NetRead, _>::new((handle, timeout), then)
    }

    /// Writes every piece, in order, copied in chunks of [`WRITE_CHUNK`].
    ///
    /// Each chunk is allocated once, at its final size, after the previous
    /// one was answered. Nothing is asked when the pieces hold no byte.
    /// Stops at the first failed chunk.
    pub async fn write(self, handle: Handle, pieces: &[&[u8]]) -> Result<(), NetError>
    where
        V: Yields<NetWrite>,
    {
        let mut left: usize = pieces.iter().map(|piece| piece.len()).sum();
        let mut chunk = Vec::with_capacity(left.min(WRITE_CHUNK));

        for piece in pieces {
            let mut piece = *piece;

            while !piece.is_empty() {
                let room = WRITE_CHUNK - chunk.len();
                let (now, rest) = piece.split_at(room.min(piece.len()));
                chunk.extend_from_slice(now);
                piece = rest;

                if chunk.len() == WRITE_CHUNK {
                    let full = mem::take(&mut chunk);
                    self.write_chunk(handle, full).await?;
                    left -= WRITE_CHUNK;
                    chunk.reserve_exact(left.min(WRITE_CHUNK));
                }
            }
        }

        if !chunk.is_empty() {
            self.write_chunk(handle, chunk).await?;
        }

        Ok(())
    }

    /// Writes `bytes`, handed to the host as they are when they fit one
    /// chunk.
    ///
    /// For bytes already in a buffer of their own, such as a command built
    /// in a `Vec`: it saves the copy [`Self::write`] makes. Past
    /// [`WRITE_CHUNK`] bytes they are copied in chunks, as by
    /// [`Self::write`]. Nothing is asked when empty.
    pub async fn write_owned(self, handle: Handle, bytes: Vec<u8>) -> Result<(), NetError>
    where
        V: Yields<NetWrite>,
    {
        if bytes.len() > WRITE_CHUNK {
            return self.write(handle, &[&bytes]).await;
        }

        if bytes.is_empty() {
            return Ok(());
        }

        self.write_chunk(handle, bytes).await
    }

    /// Asks one chunk of [`Self::write`] or [`Self::write_owned`].
    ///
    /// Every chunk is the same request type, so a vocabulary compiles one
    /// future for them all instead of one per call site.
    fn write_chunk(
        self,
        handle: Handle,
        chunk: Vec<u8>,
    ) -> Yielding<V, NetWrite, AsIs<Result<(), NetError>>>
    where
        V: Yields<NetWrite>,
    {
        Yielding::new((handle, chunk), |reply| reply)
    }

    /// Opens a stream with the settings of `profile`.
    pub fn connect(
        self,
        endpoint: NetEndpoint,
        profile: NetProfile,
    ) -> Yielding<V, NetConnect, AsIs<Result<Handle, NetError>>>
    where
        V: Yields<NetConnect>,
    {
        Yielding::new(NetConnectTo { endpoint, profile }, |reply| reply)
    }

    /// Upgrades an open stream to TLS, verifying the certificate against
    /// `host` and offering `alpn`.
    ///
    /// Refused with [`TlsUpgradeUnread`] as [`NetError::Failed`]'s source
    /// while the stream holds unread bytes, before the host sees it: they
    /// came in plaintext and must never be read as if they came over TLS.
    pub async fn tls_upgrade(
        self,
        handle: Handle,
        host: String,
        alpn: Vec<String>,
    ) -> Result<(), NetError>
    where
        V: Yields<NetTlsUpgrade>,
    {
        self.plaintext_refuse(handle).await?;

        let ask = (handle, host, alpn);
        self.r#yield::<NetTlsUpgrade, _, _>(ask, |reply| reply)
            .await
    }

    /// Accepts TLS on an open stream as its server, accepting `alpn`, the
    /// host handshaking with its own server settings.
    ///
    /// Refused with [`TlsUpgradeUnread`] as [`NetError::Failed`]'s source
    /// while the stream holds unread bytes, before the host sees it: a
    /// client pipelining commands past STARTTLS sent them in plaintext, and
    /// they must never be read as if they came over TLS.
    pub async fn tls_accept(self, handle: Handle, alpn: Vec<String>) -> Result<(), NetError>
    where
        V: Yields<NetTlsAccept>,
    {
        self.plaintext_refuse(handle).await?;

        let ask = (handle, alpn);
        self.r#yield::<NetTlsAccept, _, _>(ask, |reply| reply).await
    }

    /// Fails with [`TlsUpgradeUnread`] when the stream holds unread bytes,
    /// before a TLS handshake.
    async fn plaintext_refuse(self, handle: Handle) -> Result<(), NetError> {
        let unread = self.peek(handle, |view| view.data().len()).await;

        match unread {
            0 => Ok(()),
            unread => Err(NetError::failed(TlsUpgradeUnread(unread))),
        }
    }

    /// Closes a stream.
    pub fn close(self, handle: Handle) -> Yielding<V, NetClose, AsIs<Result<(), NetError>>>
    where
        V: Yields<NetClose>,
    {
        Yielding::new(handle, |reply| reply)
    }

    /// Runs a program to its end.
    pub fn exec(self, command: ProcessCommand) -> Yielding<V, ProcessExec, AsIs<ProcessOutput>>
    where
        V: Yields<ProcessExec>,
    {
        Yielding::new(command, |output| output)
    }

    /// Reads the host's monotonic clock.
    pub fn now(self) -> Yielding<V, TimeNow, AsIs<Duration>>
    where
        V: Yields<TimeNow>,
    {
        Yielding::new((), |now| now)
    }

    /// Sleeps for `duration`, unless the host interrupts it.
    pub fn sleep(
        self,
        duration: Duration,
    ) -> Yielding<V, TimeSleep, AsIs<Result<(), TimeInterrupted>>>
    where
        V: Yields<TimeSleep>,
    {
        Yielding::new(duration, |reply| reply)
    }

    /// Asks the host `len` random bytes, drawn from a cryptographically
    /// secure source.
    ///
    /// Fails with [`RandomError::Length`] when the host gave another number
    /// of bytes, so a short reply never passes for the bytes asked.
    pub fn random_bytes(self, len: usize) -> impl Future<Output = Result<Vec<u8>, RandomError>>
    where
        V: Yields<RandomBytes>,
    {
        let then = move |reply: Result<Vec<u8>, RandomError>| {
            let bytes = reply?;

            match bytes.len() {
                given if given == len => Ok(bytes),
                given => Err(RandomError::Length { asked: len, given }),
            }
        };

        Yielding::<V, RandomBytes, _>::new(len, then)
    }

    /// Binds a datagram socket on `local`; gives its handle and the address
    /// it was bound to.
    pub fn bind(self, local: SocketAddr) -> Yielding<V, NetBind, AsIs<BindOutput>>
    where
        V: Yields<NetBind>,
    {
        Yielding::new(local, |reply| reply)
    }

    /// Sends `datagram` to `peer`, handed to the host as it is; the host
    /// hands the emptied buffer back, for the next datagram.
    pub fn send_to(
        self,
        handle: Handle,
        peer: SocketAddr,
        datagram: Vec<u8>,
    ) -> Yielding<V, NetSendTo, AsIs<Result<Vec<u8>, NetError>>>
    where
        V: Yields<NetSendTo>,
    {
        Yielding::new((handle, peer, datagram), |reply| reply)
    }

    /// Waits for the first of a datagram or bytes on the watched handles,
    /// the deadline, or a notification; `then` sees the wake.
    ///
    /// A watched stream already holding unread bytes ends the wait at once,
    /// unseen by the host: the pump answers it, the first such handle in
    /// order, with no clock ([`NetWake::now`] is `None`). A peer having
    /// nothing more to send is never waited on.
    ///
    /// The wait asked through [`Self::r#yield`][yield], with `then` mapped
    /// over the reply's `Ok`.
    ///
    /// [yield]: #method.yield
    pub fn wait<F, T>(self, wait: NetWaitFor, then: F) -> impl Future<Output = Result<T, NetError>>
    where
        V: Yields<NetWait>,
        F: for<'r> FnOnce(NetWake<'r>) -> T,
    {
        let then = move |reply: Result<NetWake<'_>, NetError>| reply.map(then);
        Yielding::<V, NetWait, _>::new(wait, then)
    }
}
