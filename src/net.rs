//! # Network requests
//!
//! Streams to open, read, write, upgrade to TLS and close.

use core::{error::Error, fmt, time::Duration};

use alloc::{string::String, sync::Arc, vec::Vec};

use crate::{
    buffer::ReadBufferFull,
    vocab,
    vocab::{Request, Yields},
};

/// An open stream, minted by the host.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Handle(
    /// The host's own number for the stream.
    pub u32,
);

/// Why a network request failed.
///
/// The host answers every variant but [`NetError::Eof`], which
/// [`Io::read_until`](crate::io::Io::read_until) raises. A release may add
/// a variant: match it with a wildcard arm.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum NetError {
    /// A deadline the host holds passed: a read's timeout before any byte
    /// came, or the connect, TLS upgrade or write deadline a host may set.
    TimedOut,
    /// The host interrupted the request (a cancellation, a shutdown): the
    /// coroutine stops at once.
    ///
    /// An interrupted read consumed nothing. Whether the stream is still
    /// usable is the protocol's to say: mid-exchange, it is not.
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

/// A TLS upgrade or accept asked while the stream still held unread bytes.
///
/// They came before the handshake, in plaintext: read after it, they would
/// pass for bytes sent over TLS (the CVE-2011-0411 class).
/// [`Io::tls_upgrade`](crate::io::Io::tls_upgrade) and
/// [`Io::tls_accept`](crate::io::Io::tls_accept) refuse with it as
/// [`NetError::Failed`]'s source, before the host sees the request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TlsUpgradeUnread(
    /// How many bytes were unread.
    pub usize,
);

impl fmt::Display for TlsUpgradeUnread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "TLS upgrade refused: {} plaintext bytes unread", self.0)
    }
}

impl Error for TlsUpgradeUnread {}

/// A stream request refused because a run before was dropped mid-command:
/// the stream is out of step, a reply of that run maybe still on it.
///
/// A pump started on buffers out of step
/// ([`HostBuffers::out_of_step`](crate::buffer::HostBuffers::out_of_step))
/// fails every stream request with it as [`NetError::Failed`]'s source,
/// before the host sees it: a lost connection, which the host recovers
/// from with a new stream.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NetOutOfStep;

impl fmt::Display for NetOutOfStep {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Stream out of step after a run dropped mid-command")
    }
}

impl Error for NetOutOfStep {}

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
    /// Lends `data`, every byte the host holds unread, and `eof`.
    ///
    /// `eof` says whether the stream ended. The host drops the first
    /// `consumed` bytes once the view is gone.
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

    /// Marks the first `n` bytes of [`Self::data`] as read, which then starts
    /// past them.
    pub fn consume(&mut self, n: usize) {
        let n = n.min(self.data.len());
        self.data = &self.data[n..];
        *self.consumed += n;
    }
}

/// Reads more bytes into the host's buffer; replies with all unread bytes.
///
/// Asks the stream and a timeout: past it with no byte read, the host
/// answers [`NetError::TimedOut`].
///
/// A zero timeout ([`Duration::ZERO`]) reads only what is already there on
/// the stream: the host takes the bytes, or the end of the stream, that
/// came without waiting for any, and answers [`NetError::TimedOut`] at
/// once otherwise. A coroutine asks it to learn whether a peer sent
/// something or closed the stream, at the cost of no timer. The bytes an
/// earlier read left unread in the buffer do not count, the host
/// answering from the stream, not from the buffer it lent: with nothing
/// new on the stream it answers [`NetError::TimedOut`] even then,
/// so a coroutine peeks first ([`Io::peek`](crate::io::Io::peek)), as
/// io-http's reuse probe does.
pub enum NetRead {}

impl Request for NetRead {
    type Params = (Handle, Option<Duration>);
    type Output<'a> = Result<ReadView<'a>, NetError>;

    fn refuse<'a>() -> Option<Self::Output<'a>> {
        out_of_step()
    }
}

/// Writes bytes, a chunk of at most [`WRITE_CHUNK`](crate::io::WRITE_CHUNK).
pub enum NetWrite {}

impl Request for NetWrite {
    type Params = (Handle, Vec<u8>);
    type Output<'a> = Result<(), NetError>;

    fn refuse<'a>() -> Option<Self::Output<'a>> {
        out_of_step()
    }
}

/// Where a stream connects.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NetEndpoint {
    /// Plain TCP.
    Tcp {
        /// The host name.
        host: String,
        /// The port.
        port: u16,
    },
    /// TLS over TCP, `host` being the certificate name.
    Tls {
        /// The host name.
        host: String,
        /// The port.
        port: u16,
        /// The application protocols offered through ALPN (RFC 7301), most
        /// preferred first; none skips ALPN.
        alpn: Vec<String>,
    },
    /// A local unix socket.
    Unix(
        /// The socket path.
        String,
    ),
}

/// The network settings a stream opens with, as the application numbers
/// them: its TLS (trusted certificates, client certificate, provider) and
/// its proxy.
///
/// io-free names no such setting: the host maps each profile to its own,
/// and keeps the profile of each stream it opened for a later TLS
/// upgrade. An application with one set of settings uses the default,
/// `NetProfile(0)`.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct NetProfile(
    /// The application's own number for the settings.
    pub u32,
);

/// Where a stream connects, and with which settings.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NetConnectTo {
    /// Where the stream connects.
    pub endpoint: NetEndpoint,
    /// The network settings it opens with.
    pub profile: NetProfile,
}

/// Opens a stream with the settings of a profile; replies with its handle.
pub enum NetConnect {}

impl Request for NetConnect {
    type Params = NetConnectTo;
    type Output<'a> = Result<Handle, NetError>;

    fn refuse<'a>() -> Option<Self::Output<'a>> {
        out_of_step()
    }
}

/// Upgrades an open stream to TLS.
///
/// Asks the stream, the name the server's certificate must carry and the
/// application protocols offered through ALPN (RFC 7301), none skipping it.
/// The name is the session's target, which a layer tunnelling through a
/// proxy knows and the host does not: the host verifies this name, never
/// the one it connected to.
pub enum NetTlsUpgrade {}

impl Request for NetTlsUpgrade {
    type Params = (Handle, String, Vec<String>);
    type Output<'a> = Result<(), NetError>;

    fn refuse<'a>() -> Option<Self::Output<'a>> {
        out_of_step()
    }
}

/// Accepts TLS on an open stream, as the server of the handshake.
///
/// Asks the stream and the application protocols the server accepts
/// through ALPN (RFC 7301), most preferred first, none skipping it. The
/// host handshakes with its own server settings (certificate, key, client
/// authentication), which the request names none of.
///
/// Not in the [`Net`] group nor [`NetIo`]: a client never accepts TLS. A
/// server's vocabulary lists it as an entry of its own.
pub enum NetTlsAccept {}

impl Request for NetTlsAccept {
    type Params = (Handle, Vec<String>);
    type Output<'a> = Result<(), NetError>;

    fn refuse<'a>() -> Option<Self::Output<'a>> {
        out_of_step()
    }
}

/// Closes a stream; its unread bytes go with it.
pub enum NetClose {}

impl Request for NetClose {
    type Params = Handle;
    type Output<'a> = Result<(), NetError>;

    fn refuse<'a>() -> Option<Self::Output<'a>> {
        out_of_step()
    }
}

/// Every network request: what a host moving bytes answers.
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

vocab! {
    Net, NetYield, NetOutput {
        Read(NetRead),
        Write(NetWrite),
        Connect(NetConnect),
        TlsUpgrade(NetTlsUpgrade),
        Close(NetClose),
    }
}

/// The [`Net`] group of requests, for a vocabulary entry.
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
            $crate::net::NetConnect,
            $crate::net::NetTlsUpgrade,
            $crate::net::NetClose,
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
    NetTlsUpgrade,
    NetTlsAccept,
    NetClose,
);

/// The reply refusing a stream request on buffers out of step
/// ([`Request::refuse`]).
pub(crate) fn out_of_step<T>() -> Option<Result<T, NetError>> {
    Some(Err(NetError::failed(NetOutOfStep)))
}
