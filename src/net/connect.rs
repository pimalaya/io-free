//! # Connect requests
//!
//! Streams to open, with where they connect and the application's settings
//! for them.

use alloc::{string::String, vec::Vec};

use crate::{
    driver::Yielding,
    io::{AsIs, Io},
    net::{Handle, NetError},
    vocab::{Request, Vocab, Yields},
};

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
        /// The protocols offered through ALPN (RFC 7301), most preferred
        /// first; none skips ALPN.
        alpn: Vec<String>,
    },
    /// A local unix socket.
    Unix(
        /// The socket path.
        String,
    ),
}

/// The application's number for a set of network settings: TLS (trusted
/// certificates, client certificate, provider) and proxy.
///
/// The host maps each profile to its own settings, and keeps each stream's
/// for a later TLS upgrade. One set of settings is the default,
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
///
/// Never refused: a new stream is in step. A host minting again the number
/// of a closed stream forgets its buffer first
/// ([`HostBuffers::remove`](crate::buffer::HostBuffers::remove)).
pub enum NetConnect {}

impl Request for NetConnect {
    type Params = NetConnectTo;
    type Output<'a> = Result<Handle, NetError>;
}

/// The connect request asked through [`Io`].
impl<V: Vocab> Io<V> {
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
}
