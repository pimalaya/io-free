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

/// The application's number for a set of TLS settings: trusted
/// certificates, client certificate, provider.
///
/// The host maps each profile to its own settings, and keeps each stream's
/// for a later TLS upgrade. One set is the default, `NetProfile(0)`.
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

/// Opens a connection to an endpoint as the application's configuration
/// says, through a proxy or not; replies with its handle.
///
/// What libraries ask. A net module may answer it through a coroutine of
/// its own deciding the route, which asks [`NetOpen`]. Never refused: a new
/// stream is in step.
pub enum NetConnect {}

impl Request for NetConnect {
    type Params = NetConnectTo;
    type Output<'a> = Result<Handle, NetError>;
}

/// Opens a stream to the endpoint itself, the pair of
/// [`NetClose`](crate::net::NetClose); replies with its handle.
///
/// What a net module's coroutine asks once it decided the route; only a
/// plain host serves it. Never refused. A host minting again the number of
/// a closed stream forgets its buffer first ([`HostBuffers::remove`]).
///
/// [`HostBuffers::remove`]: crate::buffer::HostBuffers::remove
pub enum NetOpen {}

impl Request for NetOpen {
    type Params = NetConnectTo;
    type Output<'a> = Result<Handle, NetError>;
}

/// The connect requests asked through [`Io`].
impl<V: Vocab> Io<V> {
    /// Opens a connection to `endpoint` as the configuration says, with the
    /// TLS settings of `profile`.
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

    /// Opens a stream to `endpoint` itself, with the TLS settings of
    /// `profile`.
    pub fn open(
        self,
        endpoint: NetEndpoint,
        profile: NetProfile,
    ) -> Yielding<V, NetOpen, AsIs<Result<Handle, NetError>>>
    where
        V: Yields<NetOpen>,
    {
        Yielding::new(NetConnectTo { endpoint, profile }, |reply| reply)
    }
}

crate::slot::route!(Net: NetConnect, NetOpen);
