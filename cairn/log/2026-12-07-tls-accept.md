---
cairn: log
change: tls-accept
landed: 2026-12-07
---

# A server accepts TLS

io-smtp's server session answered STARTTLS with `NetTlsUpgrade`, a client request naming a certificate to verify and protocols to offer, meaningless on a server. The owner's review of 2026-12-07 approved a server-side request.

`NetTlsAccept` asks the server side of a TLS handshake: the handle and the ALPN protocols the coroutine accepts, most preferred first, none skipping ALPN; the host handshakes with its own server settings, which the request does not carry, and replies `Result<(), NetError>` as the upgrade does (the selected protocol is not reported, as the upgrade reports none). `Io::tls_accept` sits next to `Io::tls_upgrade` and refuses with `TlsUpgradeUnread` while the stream holds unread bytes, before the host sees it: commands a client pipelined past STARTTLS came in plaintext (the server side of CVE-2011-0411). It implements `NetFallible`, `Request::refuse` and `Forward`, accepting below through `Io::tls_accept`, refused while bytes wait there. It stays out of `net_group!`, `NetYield` and `NetIo`: every client carries them, and each host matching `NetYield` would gain an arm for a request no client asks. A server vocabulary lists it as an entry; no capability trait goes with one request.

tests/tls.rs: a server accepting TLS with its protocols; an accept over plaintext pipelined past STARTTLS refused (30 bytes unread), the host seeing none; a forwarded accept going down as asked; a forwarded accept over bytes left below refused. The two refusals fail with the check removed. 144 tests pass. Miri passes the whole suite in both aliasing models.

Consumers: io-smtp's server session switches in its own change: `Yields<NetTlsUpgrade>` to `Yields<NetTlsAccept>` in `SmtpServerIo`, the entry `TlsUpgrade(NetTlsUpgrade)` to `TlsAccept(NetTlsAccept)`, and `io.tls_upgrade(handle, host, Vec::new())` to `io.tls_accept(handle, Vec::new())`.

Capabilities moved: requests (a server accepts TLS with its own settings, added), buffers (no unread byte crosses a TLS upgrade, modified).
