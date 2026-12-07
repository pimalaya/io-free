//! # Datagram and wait requests
//!
//! Sockets keeping message boundaries, and the one request a push protocol
//! waits on: the first of a datagram (or a stream's bytes) on any of its
//! handles, a deadline on the host's clock, or a notification from the
//! application.
//!
//! A wait is asked again after each wake, with its handles and its earliest
//! deadline: the coroutine keeps its timers as values, never as requests
//! left in flight, so nothing is cancelled when one of them goes unused.

use core::{
    net::{IpAddr, SocketAddr},
    time::Duration,
};

use alloc::vec::Vec;

use crate::{
    buffer::HostBuffers,
    net::{Handle, NetError, NetFallible, ReadView, out_of_step},
    pump::{Answer, Viewed},
    vocab,
    vocab::{Request, Yields},
};

/// The most handles one wait watches.
///
/// Four, so that a wait stays small: every request of a vocabulary holding
/// the wait is as large as it. A coroutine needing more runs several waits
/// in a layer, or shares a socket between its sub-protocols, telling their
/// datagrams apart with a [`NetFilter`].
pub const NET_WAIT_HANDLES: usize = 4;

/// The handles a wait watches, held inline: a wait allocates nothing.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NetHandles {
    len: u8,
    handles: [Handle; NET_WAIT_HANDLES],
}

impl NetHandles {
    /// No handle: a wait for the deadline or a notification only.
    pub const fn none() -> Self {
        Self {
            len: 0,
            handles: [Handle(0); NET_WAIT_HANDLES],
        }
    }

    /// One handle.
    pub const fn one(handle: Handle) -> Self {
        let mut handles = Self::none();
        handles.handles[0] = handle;
        handles.len = 1;
        handles
    }

    /// Adds `handle` unless already there; panics past
    /// [`NET_WAIT_HANDLES`].
    pub fn push(&mut self, handle: Handle) {
        if self.contains(handle) {
            return;
        }

        assert!(self.len() < NET_WAIT_HANDLES, "too many handles in a wait");
        self.handles[self.len()] = handle;
        self.len += 1;
    }

    /// Whether `handle` is watched.
    pub fn contains(&self, handle: Handle) -> bool {
        self.as_slice().contains(&handle)
    }

    /// How many handles are watched.
    pub fn len(&self) -> usize {
        self.len as usize
    }

    /// Whether no handle is watched.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The watched handles, in the order they were added.
    pub fn as_slice(&self) -> &[Handle] {
        &self.handles[..self.len()]
    }
}

impl Default for NetHandles {
    fn default() -> Self {
        Self::none()
    }
}

/// What a wait watches.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct NetWaitFor {
    /// The handles whose datagrams or bytes end the wait.
    pub handles: NetHandles,
    /// When the wait ends with nothing, on the host's clock
    /// ([`TimeNow`](crate::time::TimeNow)); `None` waits for ever.
    pub deadline: Option<Duration>,
    /// The datagrams this wait takes.
    pub filter: NetFilter,
}

impl NetWaitFor {
    /// A wait on one handle for any datagram, until `deadline`.
    pub fn one(handle: Handle, deadline: Option<Duration>) -> Self {
        Self {
            handles: NetHandles::one(handle),
            deadline,
            filter: NetFilter::ANY,
        }
    }
}

/// What ended a wait.
pub enum NetWoken<'a> {
    /// One datagram came on `handle` from `from`, whole in `view`. What the
    /// closure leaves unconsumed is dropped with it: the next wake starts
    /// on the next datagram.
    Datagram {
        /// The socket it came on.
        handle: Handle,
        /// The peer that sent it.
        from: SocketAddr,
        /// The datagram.
        view: ReadView<'a>,
    },
    /// Bytes came on the stream `handle`: `view` holds every unread one,
    /// what the closure leaves unconsumed staying for the next read or
    /// wait. An empty view with [`ReadView::eof`] is the stream's end.
    Bytes {
        /// The stream they came on.
        handle: Handle,
        /// The unread bytes.
        view: ReadView<'a>,
    },
    /// The deadline passed.
    Deadline,
    /// The application has something for the coroutine, to ask with a
    /// request of its own. Not an interruption: the coroutine goes on.
    Notified,
}

/// A wake, and the host's clock when it happened.
pub struct NetWake<'a> {
    /// The host's clock at the wake, as [`TimeNow`](crate::time::TimeNow)
    /// would answer: a coroutine keeping timers needs no clock request.
    ///
    /// `None` when the pump answered the wait itself, from bytes a stream
    /// already held unread: the host was not asked, so no time passed
    /// that the coroutine has not seen, and its own last reading stands.
    /// Never `None` on a datagram, a deadline or a notification.
    pub now: Option<Duration>,
    /// What ended the wait.
    pub woken: NetWoken<'a>,
}

/// Waits for the first of a datagram or bytes on any watched handle, the
/// deadline, or a notification.
///
/// The pump answers it itself, unseen by the host, when a watched stream
/// already holds unread bytes. The host answers
/// [`NetError::Interrupted`] to stop the coroutine, as for any network
/// request.
pub enum NetWait {}

impl Request for NetWait {
    type Params = NetWaitFor;
    type Output<'a> = Result<NetWake<'a>, NetError>;

    fn unread_handles(wait: &NetWaitFor) -> &[Handle] {
        wait.handles.as_slice()
    }

    /// A stream's unread bytes, with no clock: the host was not asked.
    fn wake<'a>(handle: Handle, view: ReadView<'a>) -> Self::Output<'a> {
        Ok(NetWake {
            now: None,
            woken: NetWoken::Bytes { handle, view },
        })
    }

    fn refuse<'a>() -> Option<Self::Output<'a>> {
        out_of_step()
    }
}

/// Puts the wake the host recorded in the vocabulary's output sum.
fn wake_reply<'b, V: Yields<NetWait>>(viewed: Viewed, view: ReadView<'b>) -> V::Output<'b> {
    let handle = viewed.handle;

    let woken = match viewed.from {
        Some(from) => NetWoken::Datagram { handle, from, view },
        None => NetWoken::Bytes { handle, view },
    };

    V::reply(Ok(NetWake {
        now: viewed.now,
        woken,
    }))
}

/// Answering a wait.
impl<V: Yields<NetWait>, B: HostBuffers> Answer<'_, V, B> {
    /// Records a datagram of `n` bytes from `from`, received into
    /// [`Self::spare`], the answer to a wait, at `now` on the host's clock.
    ///
    /// The coroutine sees it whole and alone: what it leaves unconsumed is
    /// dropped once it returns.
    pub fn received(mut self, handle: Handle, from: SocketAddr, n: usize, now: Duration) {
        self.buffers().filled(handle, n);
        self.woken(handle, Some(from), Some(now));
    }

    /// Records `n` bytes read from the stream `handle` into
    /// [`Self::spare`], zero meaning its end, the answer to a wait, at `now`
    /// on the host's clock.
    pub fn streamed(mut self, handle: Handle, n: usize, now: Duration) {
        self.buffers().filled(handle, n);
        self.woken(handle, None, Some(now));
    }

    /// Answers a wait with the bytes `handle`'s buffer already recorded, a
    /// datagram from `from` or a stream's bytes, for a forwarded wait.
    pub(crate) fn woken(self, handle: Handle, from: Option<SocketAddr>, now: Option<Duration>) {
        let viewed = Viewed { handle, from, now };
        self.viewed(viewed, wake_reply::<V>);
    }
}

/// Binds a datagram socket on a local address; replies with its handle and
/// the address it was bound to (the port the host picked for port 0).
pub enum NetBind {}

impl Request for NetBind {
    type Params = SocketAddr;
    type Output<'a> = Result<(Handle, SocketAddr), NetError>;

    fn refuse<'a>() -> Option<Self::Output<'a>> {
        out_of_step()
    }
}

/// Sends one datagram to a peer.
///
/// The host sends it whole or fails; it never splits it. It hands the
/// buffer back, emptied, so a coroutine sending at packet rate reuses it
/// and allocates nothing per datagram.
pub enum NetSendTo {}

impl Request for NetSendTo {
    type Params = (Handle, SocketAddr, Vec<u8>);
    type Output<'a> = Result<Vec<u8>, NetError>;

    fn refuse<'a>() -> Option<Self::Output<'a>> {
        out_of_step()
    }
}

/// Every datagram request: what a host with datagram sockets answers.
pub trait DatagramIo: Yields<NetBind> + Yields<NetSendTo> + Yields<NetWait> {}

impl<V> DatagramIo for V where V: Yields<NetBind> + Yields<NetSendTo> + Yields<NetWait> {}

vocab! {
    Datagram, DatagramYield, DatagramOutput {
        Bind(NetBind),
        SendTo(NetSendTo),
        Wait(NetWait),
    }
}

/// The [`Datagram`] group of requests, for a vocabulary entry.
///
/// Embedded by an entry written `Datagram(group io_free::datagram_group)`.
#[macro_export]
macro_rules! datagram_group {
    (@yield) => { $crate::datagram::DatagramYield };
    (@output $a:lifetime) => { $crate::datagram::DatagramOutput<$a> };
    (@embed $($args:tt)*) => {
        $crate::vocab!(@embed $crate::datagram::Datagram, [
            $crate::datagram::NetBind,
            $crate::datagram::NetSendTo,
            $crate::datagram::NetWait,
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

net_fallible!(NetBind, NetSendTo, NetWait);

/// The most bytes a [`NetFilter`] compares: a STUN transaction ID (RFC
/// 8489).
pub const NET_FILTER_BYTES: usize = 12;

/// Which datagrams a wait takes, as plain data: a host or a layer applies
/// it without running the coroutine.
///
/// A datagram matches when it comes from the filter's peer (any when
/// unset), its first byte lies in the filter's range (RFC 7983
/// demultiplexes STUN, DTLS and SRTP this way) and it holds the filter's
/// bytes at their offset (a STUN transaction ID, an SSRC). Bytes of a
/// stream are never filtered.
///
/// The peer is compared by address and port only: an IPv6 flow label
/// changes from one datagram to the next, and is not the peer's.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NetFilter {
    from: Option<(IpAddr, u16)>,
    first: (u8, u8),
    at: u8,
    len: u8,
    bytes: [u8; NET_FILTER_BYTES],
}

impl NetFilter {
    /// Every datagram.
    pub const ANY: Self = Self {
        from: None,
        first: (0, 255),
        at: 0,
        len: 0,
        bytes: [0; NET_FILTER_BYTES],
    };

    /// Only datagrams from `peer`.
    pub const fn from(mut self, peer: SocketAddr) -> Self {
        self.from = Some((peer.ip(), peer.port()));
        self
    }

    /// Only datagrams whose first byte lies in `low..=high`.
    pub const fn first(mut self, low: u8, high: u8) -> Self {
        self.first = (low, high);
        self
    }

    /// Only datagrams holding `bytes` at offset `at`; panics past
    /// [`NET_FILTER_BYTES`].
    pub fn bytes_at(mut self, at: u8, bytes: &[u8]) -> Self {
        assert!(bytes.len() <= NET_FILTER_BYTES, "filter bytes too long");
        self.at = at;
        self.len = bytes.len() as u8;
        self.bytes[..bytes.len()].copy_from_slice(bytes);
        self
    }

    /// Whether this filter takes every datagram.
    pub fn is_any(&self) -> bool {
        *self == Self::ANY
    }

    /// Whether the datagram `data` from `peer` matches.
    pub fn matches(&self, peer: SocketAddr, data: &[u8]) -> bool {
        if self
            .from
            .is_some_and(|from| from != (peer.ip(), peer.port()))
        {
            return false;
        }

        if self.first != (0, 255) {
            match data.first() {
                Some(byte) if (self.first.0..=self.first.1).contains(byte) => {}
                _ => return false,
            }
        }

        let at = self.at as usize;
        let len = self.len as usize;
        len == 0 || data.get(at..at + len) == Some(&self.bytes[..len])
    }
}

impl Default for NetFilter {
    fn default() -> Self {
        Self::ANY
    }
}
