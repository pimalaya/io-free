---
cairn: change
id: tls-session-target
status: landed
created: 2026-12-04
---

# TLS session target

Night audit finding 43. A TLS upgrade asked only a handle: the host verified the certificate against the host it connected to. A layer tunnelling through a proxy (connect to the proxy in TCP, `CONNECT target`, then upgrade) could not name its target, so the host verified the proxy's name, and a proxy holding a valid certificate of its own could read the session. No TLS request carried ALPN either, while the core's own design shares one host between the coroutines of several protocols: such a host could not offer `smtp` to one session and `http/1.1` to another, and offering both gives up ALPN's defence against cross-protocol attacks (ALPACA).

The name and the protocols belong to the session, not to the host: `NetTlsUpgrade` asks `(Handle, String, Vec<String>)`, the stream, the name the certificate must carry and the ALPN protocols, and `NetEndpoint::Tls` gains `alpn`. `Io::tls_upgrade` takes the three.

Left out on purpose, from the same finding:

- No proxy and no host profile key in the requests. The proxy, the certificates the client presents or pins, and every other account setting stay with the host instance its caller builds per account, as the family's clients do (`SmtpClientStdConnectOptions`); a proxy written as a coroutine is a layer, which this change makes able to name its target.
- No `#[non_exhaustive]` on `NetEndpoint` and `NetError`: the owner's rule of 2026-11-21 keeps APIs free of it, a breaking change landing with its feature instead.

Every host breaks, which 0.x allows. Consumers moved: io-smtp (session options, std and shared hosts, examples, scripted tests). The IMAP port asks neither request and builds unchanged.
