---
cairn: tasks
change: tls-session-target
---

# Tasks

- [x] `NetTlsUpgrade` asks the stream, the certificate name and the ALPN protocols; `NetEndpoint::Tls` carries `alpn`
- [x] `Io::tls_upgrade(handle, host, alpn)`, still refusing over unread bytes; the forwarded upgrade passes the name and the protocols down through it, which tests/nesting.rs checks arrive as asked through the layers
- [x] A test with a proxy layer whose upgrade names the target, failing on the tree before (the upgrade carried `Handle(1)` only)
- [x] io-smtp moved: `SmtpSessionOpenOptions::alpn`, hosts honouring the asked name and protocols
- [x] Core, io-smtp and IMAP port suites, clippy
- [x] Fold into spec, log, archive; CHANGELOG
