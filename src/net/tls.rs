//! # TLS requests
//!
//! Open streams to upgrade to TLS, as the client or the server of the
//! handshake.
//!
//! Both refuse while the stream holds unread bytes: they came in plaintext,
//! and read after the handshake they would pass for bytes sent over TLS.

use core::{error::Error, fmt, slice};

use alloc::{string::String, vec::Vec};

use crate::{
    io::Io,
    net::{Handle, NetError},
    vocab::{Request, Vocab, Yields},
};

/// A TLS handshake asked while the stream still held unread bytes.
///
/// [`Io::tls_upgrade`] and [`Io::tls_accept`] refuse with it as
/// [`NetError::Failed`]'s source, before the host sees the request
/// (the CVE-2011-0411 class).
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

/// What [`NetTlsUpgrade`] asks.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NetTlsUpgradeParams {
    /// The stream to upgrade.
    pub handle: Handle,
    /// The name the certificate is verified against.
    pub host: String,
    /// The protocols offered through ALPN (RFC 7301), most preferred first;
    /// none skips ALPN.
    pub alpn: Vec<String>,
}

/// Upgrades an open stream to TLS, as the client.
///
/// The host verifies the name asked, never the one it connected to: a proxy
/// layer knows the target, the host does not.
pub enum NetTlsUpgrade {}

impl Request for NetTlsUpgrade {
    type Params = NetTlsUpgradeParams;
    type Output<'a> = Result<(), NetError>;

    fn handles(ask: &NetTlsUpgradeParams) -> &[Handle] {
        slice::from_ref(&ask.handle)
    }

    fn refuse<'a>(err: NetError) -> Option<Self::Output<'a>> {
        Some(Err(err))
    }
}

/// What [`NetTlsAccept`] asks.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NetTlsAcceptParams {
    /// The stream to accept TLS on.
    pub handle: Handle,
    /// The protocols accepted through ALPN, most preferred first; none skips
    /// ALPN.
    pub alpn: Vec<String>,
}

/// Accepts TLS on an open stream, as the server.
///
/// The host brings its own certificate and key. In the
/// [`Net`](crate::net::Net) group, served by the module owning the stream,
/// but out of [`NetIo`](crate::net::NetIo): a client never accepts TLS.
pub enum NetTlsAccept {}

impl Request for NetTlsAccept {
    type Params = NetTlsAcceptParams;
    type Output<'a> = Result<(), NetError>;

    fn handles(ask: &NetTlsAcceptParams) -> &[Handle] {
        slice::from_ref(&ask.handle)
    }

    fn refuse<'a>(err: NetError) -> Option<Self::Output<'a>> {
        Some(Err(err))
    }
}

/// The TLS requests asked through [`Io`], refused with [`TlsUpgradeUnread`]
/// while the stream holds unread bytes.
impl<V: Vocab> Io<V> {
    /// Upgrades an open stream to TLS, verifying the certificate against
    /// `host` and offering `alpn`.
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

        let ask = NetTlsUpgradeParams { handle, host, alpn };
        self.r#yield::<NetTlsUpgrade, _, _>(ask, |reply| reply)
            .await
    }

    /// Accepts TLS on an open stream as its server, accepting `alpn`.
    ///
    /// Commands a client pipelined past STARTTLS came in plaintext: they are
    /// refused here, never read as if they came over TLS.
    pub async fn tls_accept(self, handle: Handle, alpn: Vec<String>) -> Result<(), NetError>
    where
        V: Yields<NetTlsAccept>,
    {
        self.plaintext_refuse(handle).await?;

        let ask = NetTlsAcceptParams { handle, alpn };
        self.r#yield::<NetTlsAccept, _, _>(ask, |reply| reply).await
    }

    async fn plaintext_refuse(self, handle: Handle) -> Result<(), NetError> {
        let unread = self.peek(handle, |view| view.data().len()).await;

        match unread {
            0 => Ok(()),
            unread => Err(NetError::failed(TlsUpgradeUnread(unread))),
        }
    }
}

crate::slot::route!(Net: NetTlsUpgrade, NetTlsAccept);
