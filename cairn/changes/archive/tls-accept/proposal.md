---
cairn: change
id: tls-accept
status: landed
created: 2026-12-07
---

# A server accepts TLS

## Why

io-smtp's server session answers STARTTLS with `NetTlsUpgrade`, a client request: it asks the name the peer's certificate must carry and the ALPN protocols to offer. On a server both mean nothing: the host handshakes as the server, with the certificate of its own configuration, and selects a protocol among those the client offers. io-smtp fills the name with its own hostname and offers no protocol, and a host answering it must guess that this upgrade is a server's. The owner's review of 2026-12-07 (point 4) approved a server-side request.

## What

- `NetTlsAccept`, a network request: the server side of a TLS handshake on an open stream. Its params are the handle and the application protocols the coroutine accepts through ALPN (RFC 7301), most preferred first, none skipping ALPN. Its reply is `Result<(), NetError>`, as the upgrade's.
- Nothing the host's server configuration holds travels with it: the certificate, its key, the client authentication and the TLS versions are the host's. The ALPN protocols are the coroutine's, since they name the protocol it speaks: one host serving several protocols on several ports accepts each session with its own.
- The selected protocol is not in the reply, as the upgrade's reply carries none: a coroutine accepting one protocol, or none, needs none. A server accepting several would need it, along with a client offering several; both requests would change together, and no crate of the family needs it today.
- `Io::tls_accept(handle, alpn)`, next to `Io::tls_upgrade`, refused with `TlsUpgradeUnread` as `NetError::Failed`'s source while the stream holds unread bytes, before the host sees it: bytes a client pipelined after STARTTLS came in plaintext and must never be read as if they came over TLS. That is the server side of CVE-2011-0411, the class's first instance (Postfix).
- `Forward` for `NetTlsAccept`, as `NetTlsUpgrade` has: it accepts below through `Io::tls_accept`, refused while bytes wait unread there, the ALPN protocols going down as asked.
- `NetFallible` and `Request::refuse` (cairn/changes/archive/pump-out-of-step), as every network request.

### Not in the Net group

`NetTlsAccept` stays out of `net_group!`, `NetYield` and `NetIo`, as a request of its own that a server's vocabulary lists as an entry (`TlsAccept(NetTlsAccept)`) and a server coroutine bounds with `Yields<NetTlsAccept>`. Every Net vocabulary would otherwise carry it, and every client never asks it:

- each host matching `NetYield` (pimalaya-stream's `NetHost::answer`, pimalaya-tests' scripted host, the scripted hosts of io-imap, io-smtp, io-managesieve and io-http) would gain an arm for a request no client asks, and a client host would have to answer a server handshake it cannot make;
- `NetIo` bounds every client coroutine of the family: the bound would be wider than what they ask.

No capability trait goes with it: one request needs no trait over `Yields<NetTlsAccept>`. A server group can come when a second server crate needs one.

## Consumers

io-smtp's server session (src/server/session.rs) switches, not in this change: in `SmtpServerIo` and its `vocab!` entry, `Yields<NetTlsUpgrade>` becomes `Yields<NetTlsAccept>` and `TlsUpgrade(NetTlsUpgrade)` becomes `TlsAccept(NetTlsAccept)`, and the STARTTLS step calls `io.tls_accept(handle, Vec::new())` instead of `io.tls_upgrade(handle, host, Vec::new())`, the hostname no longer passed; its hosts and tests answer `SmtpServerYield::TlsAccept((handle, alpn))` with a server handshake. Nothing else moves: the request is additive.
