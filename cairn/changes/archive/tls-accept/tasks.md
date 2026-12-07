---
cairn: tasks
change: tls-accept
---

# Tasks

- [x] Tests first (tests/tls.rs): a server accepts TLS with its protocols; an accept over plaintext pipelined past STARTTLS is refused before the host sees it; a forwarded accept goes down as asked; a forwarded accept over bytes left below is refused. The two refusals seen failing with the check removed from `Io::tls_accept`
- [x] `NetTlsAccept` (handle, ALPN protocols accepted), `NetFallible`, `Request::refuse`; out of `net_group!`, `NetYield` and `NetIo`
- [x] `Io::tls_accept` next to `Io::tls_upgrade`, both refusing over unread bytes through one private helper
- [x] `Forward` for `NetTlsAccept`
- [x] Miri in both aliasing models, the whole suite, clippy, `--no-default-features`, docs, fmt, cairn verify
- [x] Fold into cairn/spec/requests.md and buffers.md, log, archive; CHANGELOG
- [ ] io-smtp's server session switches to `NetTlsAccept` (its own change, after the re-pin)
