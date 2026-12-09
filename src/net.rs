//! # Network requests
//!
//! Streams to read, write and close, with their handle, error and view of
//! the host's unread bytes.
//!
//! Opening a stream is in [`connect`], TLS in [`tls`], the multi-handle wait
//! in [`wait`] and sockets keeping message boundaries in [`datagram`]. Every
//! network request belongs to the [`Net`] group and to
//! [`slot::Net`](crate::slot::Net), so one module owns every handle.

pub mod connect;
pub mod datagram;
pub mod tls;
pub mod wait;

use core::{error::Error, fmt, future::Future, mem, slice, time::Duration};

use alloc::{sync::Arc, vec::Vec};

use crate::{
    buffer::ReadBufferFull,
    driver::{Peek, PeekOrRead, Yielding},
    io::{AsIs, Io, WRITE_CHUNK},
    net::{
        connect::{NetConnect, NetOpen},
        datagram::{NetBind, NetSendTo},
        tls::{NetTlsAccept, NetTlsUpgrade},
        wait::NetWait,
    },
    vocab,
    vocab::{Request, Vocab, Yields},
};

/// Why a network request failed.
///
/// The host answers every variant but [`NetError::Eof`], which
/// [`Io::read_until`] raises. A release may add a variant: match it with a
/// wildcard arm.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum NetError {
    /// A deadline of the host passed: a read's timeout before any byte, or a
    /// connect, TLS or write deadline.
    TimedOut,
    /// The host interrupted the request: the coroutine stops at once.
    ///
    /// The read consumed nothing. Whether the stream stays usable is the
    /// protocol's to say: mid-exchange, it does not.
    Interrupted,
    /// The stream's read buffer reached its limit.
    BufferFull(ReadBufferFull),
    /// The stream ended before the read completed.
    Eof,
    /// The host's own error, whole: it is this error's source.
    Failed(Arc<dyn Error + Send + Sync>),
}

impl NetError {
    /// Wraps the host's own error, keeping its source chain.
    pub fn failed(err: impl Error + Send + Sync + 'static) -> Self {
        Self::Failed(Arc::new(err))
    }
}

impl fmt::Display for NetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TimedOut => f.write_str("Network request timed out"),
            Self::Interrupted => f.write_str("Network request interrupted by the host"),
            Self::BufferFull(_) => f.write_str("Network read buffer full"),
            Self::Eof => f.write_str("Stream ended before the read completed"),
            Self::Failed(_) => f.write_str("Network request failed"),
        }
    }
}

impl Error for NetError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::BufferFull(err) => Some(err),
            Self::Failed(err) => Some(&**err),
            _ => None,
        }
    }
}

impl From<ReadBufferFull> for NetError {
    fn from(err: ReadBufferFull) -> Self {
        Self::BufferFull(err)
    }
}

/// A stream request refused because a run before was dropped mid-command.
///
/// A pump fails every request on a stream out of step with it as
/// [`NetError::Failed`]'s source, unseen by the host: a reply of the dropped
/// run may still be on the stream, so the session closes it and opens a new
/// one. Requests on other streams, and connects, go through.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NetOutOfStep;

impl fmt::Display for NetOutOfStep {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Stream out of step after a run dropped mid-command")
    }
}

impl Error for NetOutOfStep {}

/// A stream request refused because its run already touches the most open
/// streams a pump keeps track of ([`RUN_STREAMS`](crate::pump::RUN_STREAMS)).
///
/// A pump fails it with it as [`NetError::Failed`]'s source, unseen by the
/// host: dropped, the run could not mark that stream out of step. Closing a
/// stream makes room.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NetTooManyStreams;

impl fmt::Display for NetTooManyStreams {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Too many open streams in one run")
    }
}

impl Error for NetTooManyStreams {}

/// An open stream, minted by the host.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Handle(
    /// The host's own number for the stream.
    pub u32,
);

/// A network request, whose reply may be a [`NetError`].
pub trait NetFallible: Request {
    /// The reply carrying `err`.
    fn fail<'a>(err: NetError) -> Self::Output<'a>;
}

/// The host's unread bytes for a stream, lent for one closure.
pub struct ReadView<'a> {
    data: &'a [u8],
    eof: bool,
    consumed: &'a mut usize,
}

impl<'a> ReadView<'a> {
    /// Lends `data`, every unread byte, and whether the stream ended.
    ///
    /// The host drops the first `consumed` bytes once the view is gone.
    pub fn new(data: &'a [u8], eof: bool, consumed: &'a mut usize) -> Self {
        *consumed = 0;

        Self {
            data,
            eof,
            consumed,
        }
    }

    /// The unread bytes this view has not consumed yet.
    pub fn data(&self) -> &'a [u8] {
        self.data
    }

    /// Whether the stream ended.
    pub fn eof(&self) -> bool {
        self.eof
    }

    /// Consumes the first `n` bytes of [`Self::data`], which then starts past
    /// them.
    pub fn consume(&mut self, n: usize) {
        let n = n.min(self.data.len());
        self.data = &self.data[n..];
        *self.consumed += n;
    }
}

/// What [`NetRead`] asks.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NetReadParams {
    /// The stream to read.
    pub handle: Handle,
    /// How long to wait for a first byte; `None` waits as long as it takes.
    pub timeout: Option<Duration>,
}

/// Reads more bytes into the host's buffer; replies with every unread byte.
///
/// Past the timeout with no byte, the host answers [`NetError::TimedOut`]. A
/// zero timeout takes only what already came, arming no timer: the buffer's
/// unread bytes do not count, so a coroutine asking peeks first.
pub enum NetRead {}

impl Request for NetRead {
    type Params = NetReadParams;
    type Output<'a> = Result<ReadView<'a>, NetError>;

    fn handles(ask: &NetReadParams) -> &[Handle] {
        slice::from_ref(&ask.handle)
    }

    fn refuse<'a>(err: NetError) -> Option<Self::Output<'a>> {
        Some(Err(err))
    }
}

/// What [`NetWrite`] asks.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NetWriteParams {
    /// The stream to write.
    pub handle: Handle,
    /// The chunk, at most [`WRITE_CHUNK`] bytes.
    pub bytes: Vec<u8>,
}

/// Writes a chunk of at most [`WRITE_CHUNK`] bytes.
pub enum NetWrite {}

impl Request for NetWrite {
    type Params = NetWriteParams;
    type Output<'a> = Result<(), NetError>;

    fn handles(ask: &NetWriteParams) -> &[Handle] {
        slice::from_ref(&ask.handle)
    }

    fn refuse<'a>(err: NetError) -> Option<Self::Output<'a>> {
        Some(Err(err))
    }
}

/// Closes a stream; its unread bytes and its out-of-step mark go with it.
///
/// Never refused: closing a stream out of step is how a session recovers.
/// The host forgets the stream's buffer ([`HostBuffers::remove`]).
///
/// [`HostBuffers::remove`]: crate::buffer::HostBuffers::remove
pub enum NetClose {}

impl Request for NetClose {
    type Params = Handle;
    type Output<'a> = Result<(), NetError>;

    fn closes(ask: &Handle) -> Option<Handle> {
        Some(*ask)
    }
}

/// Every stream request: what a host moving bytes answers.
pub trait NetIo:
    Yields<NetRead> + Yields<NetWrite> + Yields<NetConnect> + Yields<NetTlsUpgrade> + Yields<NetClose>
{
}

impl<V> NetIo for V where
    V: Yields<NetRead>
        + Yields<NetWrite>
        + Yields<NetConnect>
        + Yields<NetTlsUpgrade>
        + Yields<NetClose>
{
}

/// The stream requests with [`NetOpen`] in place of [`NetConnect`]: what a
/// net module's coroutine deciding a connection's route asks.
///
/// Bounded by it alone, that coroutine cannot ask [`NetConnect`], which
/// would reach its own module's coroutine again, and again.
pub trait NetOpenIo:
    Yields<NetRead> + Yields<NetWrite> + Yields<NetOpen> + Yields<NetTlsUpgrade> + Yields<NetClose>
{
}

impl<V> NetOpenIo for V where
    V: Yields<NetRead>
        + Yields<NetWrite>
        + Yields<NetOpen>
        + Yields<NetTlsUpgrade>
        + Yields<NetClose>
{
}

vocab! {
    Net, NetYield, NetOutput {
        Read(NetRead),
        Write(NetWrite),
        Connect(NetConnect),
        Open(NetOpen),
        TlsUpgrade(NetTlsUpgrade),
        TlsAccept(NetTlsAccept),
        Close(NetClose),
        Bind(NetBind),
        SendTo(NetSendTo),
        Wait(NetWait),
    }
}

/// The [`Net`] group of requests, for a vocabulary entry: every network
/// request, streams and datagram sockets alike.
///
/// Embedded by an entry written `Net(group io_free::net_group)`.
#[macro_export]
macro_rules! net_group {
    (@yield) => { $crate::net::NetYield };
    (@output $a:lifetime) => { $crate::net::NetOutput<$a> };
    (@embed $($args:tt)*) => {
        $crate::vocab!(@embed $crate::net::Net, [
            $crate::net::NetRead,
            $crate::net::NetWrite,
            $crate::net::connect::NetConnect,
            $crate::net::connect::NetOpen,
            $crate::net::tls::NetTlsUpgrade,
            $crate::net::tls::NetTlsAccept,
            $crate::net::NetClose,
            $crate::net::datagram::NetBind,
            $crate::net::datagram::NetSendTo,
            $crate::net::wait::NetWait,
        ], $($args)*);
    };
}

macro_rules! net_fallible {
    ($($q:ty),* $(,)?) => {
        $(
            impl NetFallible for $q {
                fn fail<'a>(err: NetError) -> Self::Output<'a> {
                    Err(err)
                }
            }
        )*
    };
}

net_fallible!(
    NetRead,
    NetWrite,
    NetConnect,
    NetOpen,
    NetTlsUpgrade,
    NetTlsAccept,
    NetClose,
    NetBind,
    NetSendTo,
    NetWait,
);

/// The stream requests asked through [`Io`].
impl<V: Vocab> Io<V> {
    /// Asks for more bytes; `then` sees every unread byte and says how many
    /// it consumed.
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
    /// A zero `timeout` takes only what already came on the stream, not the
    /// buffer's unread bytes: a coroutine asking whether any byte is there
    /// [`Self::peek`]s first.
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

    /// Lends the unread bytes of a stream without reading any, as a read.
    ///
    /// No host sees it: the pump answers from its own buffer.
    pub fn peek<F, T>(self, handle: Handle, then: F) -> Peek<V, F>
    where
        F: for<'r> FnOnce(ReadView<'r>) -> T,
    {
        Peek::new(handle, then)
    }

    /// Reads until `then` returns something, failing with [`NetError::Eof`]
    /// when the stream ends first.
    ///
    /// Unread bytes come first, without a read: a peer with nothing more to
    /// send is never waited on. `then` sees the whole view each time, so a
    /// scan resumes from an offset it keeps, or costs n² over small reads.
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
        Yielding::<V, NetRead, _>::new(NetReadParams { handle, timeout }, then)
    }

    /// Writes every piece, in order, copied in chunks of [`WRITE_CHUNK`].
    ///
    /// Each chunk is allocated once, at its final size, after the previous
    /// one was answered. Nothing is asked for no byte; the first failed chunk
    /// stops it.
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
    /// Saves the copy of [`Self::write`] for a buffer already owned, such as
    /// a command built in a `Vec`. Larger, it is copied in chunks.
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

    /// Asks one chunk of a write.
    ///
    /// One request type for every chunk, so a vocabulary compiles one future
    /// for them all instead of one per call site.
    fn write_chunk(
        self,
        handle: Handle,
        chunk: Vec<u8>,
    ) -> Yielding<V, NetWrite, AsIs<Result<(), NetError>>>
    where
        V: Yields<NetWrite>,
    {
        let ask = NetWriteParams {
            handle,
            bytes: chunk,
        };

        Yielding::new(ask, |reply| reply)
    }

    /// Closes a stream.
    pub fn close(self, handle: Handle) -> Yielding<V, NetClose, AsIs<Result<(), NetError>>>
    where
        V: Yields<NetClose>,
    {
        Yielding::new(handle, |reply| reply)
    }
}

crate::slot::route!(Net: NetRead, NetWrite, NetClose);
