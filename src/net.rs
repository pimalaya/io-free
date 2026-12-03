//! # Network requests
//!
//! Streams to open, read, write, upgrade to TLS and close.

use alloc::{string::String, vec::Vec};

use crate::{
    vocab,
    vocab::{Request, Yields},
};

/// An open stream, minted by the host.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Handle(
    /// The host's own number for the stream.
    pub u32,
);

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

    /// Every byte the host holds unread.
    pub fn data(&self) -> &'a [u8] {
        self.data
    }

    /// Whether the stream ended.
    pub fn eof(&self) -> bool {
        self.eof
    }

    /// Marks the first `n` bytes as read.
    pub fn consume(&mut self, n: usize) {
        *self.consumed = (*self.consumed + n).min(self.data.len());
    }
}

/// Reads more bytes into the host's buffer; replies with all unread bytes.
pub enum NetRead {}

impl Request for NetRead {
    type Ask = Handle;
    type Reply<'a> = ReadView<'a>;
}

/// Writes bytes, a chunk of at most [`WRITE_CHUNK`](crate::io::WRITE_CHUNK).
pub enum NetWrite {}

impl Request for NetWrite {
    type Ask = (Handle, Vec<u8>);
    type Reply<'a> = ();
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
    },
    /// A local unix socket.
    Unix(
        /// The socket path.
        String,
    ),
}

/// Opens a stream; replies with its handle.
pub enum NetConnect {}

impl Request for NetConnect {
    type Ask = NetEndpoint;
    type Reply<'a> = Handle;
}

/// Upgrades an open stream to TLS, its connect host being the certificate name.
pub enum NetTlsUpgrade {}

impl Request for NetTlsUpgrade {
    type Ask = Handle;
    type Reply<'a> = ();
}

/// Closes a stream; its unread bytes go with it.
pub enum NetClose {}

impl Request for NetClose {
    type Ask = Handle;
    type Reply<'a> = ();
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
    Net, NetYield, NetReply {
        Read(NetRead),
        Write(NetWrite),
        Connect(NetConnect),
        TlsUpgrade(NetTlsUpgrade),
        Close(NetClose),
    }
}

/// The [`Net`] group of requests, for a vocabulary entry.
///
/// Embedded by an entry written `Net(group pimalaya_coroutine::net_group)`.
#[macro_export]
macro_rules! net_group {
    (@yield) => { $crate::net::NetYield };
    (@reply $a:lifetime) => { $crate::net::NetReply<$a> };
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
