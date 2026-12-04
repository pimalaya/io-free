---
cairn: log
change: tls-session-target
landed: 2026-12-04
---

# TLS session target

Night audit finding 43. `NetTlsUpgrade` asked a handle only, so the host verified the certificate against the host it connected to: a layer tunnelling through a proxy could not name its target, and the host verified the proxy's name. No TLS request carried ALPN, so a host shared by several protocols, which the core is designed for, could not offer each session its own.

`NetTlsUpgrade` now asks `(Handle, String, Vec<String>)`: the stream, the certificate name and the ALPN protocols. `NetEndpoint::Tls` gains `alpn`, and `Io::tls_upgrade` takes the three, still peeking first and refusing over unread bytes; the forwarded upgrade goes through it with the asked name and protocols. A test runs an HTTP CONNECT proxy as a layer and checks its upgrade names the target; on the tree before, that upgrade carried `Handle(1)` and nothing else.

The finding's proxy setting and host profile key were left out, account settings staying with the host instance built per account, and so was `#[non_exhaustive]`, which the owner's rule of 2026-11-21 keeps out of the APIs.

io-smtp moved: `SmtpSessionOpenOptions::alpn`, STARTTLS refused on a unix socket, and its hosts offering the asked protocols and refusing a certificate name they cannot verify.

Capabilities moved: requests (new: a TLS session names its target and its protocols).
