---
cairn: change
id: the-app-catalogue
part: journal
---

# Journal

Run of the plan from 2026-12-09, autonomous (owner: "va en autonomie à travers le plan en entier, commit au fur et à mesure"). Nothing is pushed: every commit below is local. The push order at the end is io-free first, then io-socks (once its GitHub repository exists), io-free-hosts, io-http, the other libraries, applications, each relocked on the pushed revisions.

## Commits

- io-free 17b1daf: out of step per stream.
- io-free dabf772: the app catalogue (`app!`, `app_async!`, `run_traits!`, `NetOpen`, `EnvGet`, `NotifySend`, `Time` group, `App::close`). 168 tests, Miri clean in both aliasing models.
- io-socks a023914: new local repository (no remote), carved out of io-proxy f10aff8. Its Cargo.lock points at a path snapshot of io-free: relock once io-free is pushed.

- io-smtp d31b738: its pending port of 2026-12-08 (follow io-free master) committed as found, before phase 4.
- io-http bd9d5ce: io-free master paths, `http11_connect` (named with the `Http11` prefix of io-http's wire-format rule, not `http_connect`) behind a new `connect` feature needing no `url`; `url` a feature of its own, implied by `client` and `serde`.
- io-http 435d79e: `HttpRun`/`HttpRunAsync` replace the std client, the `std` feature and pimalaya-stream go; a reused connection left out of step is reopened for any method. 360 tests. A subagent ran `git checkout -- Cargo.lock` there by mistake, discarding only its own build's lock rewrite.
- io-free-hosts fa35597: every host a slot-form module built from its view; `net::std` serves `NetConnect` through the decision coroutine (direct, SOCKS5, system proxy via `EnvGet`, `no_proxy`); `env::std`, `notify::dbus` (the dbus crate, not notify-rust, whose errors cannot tell an absent service from a failure), `notify::zbus`. `tls_upgrade` verifies the name its request asks (io-free's spec requirement). 110 tests, live SOCKS5 against Docker 4/4.
- io-free, uncommitted: one net slot, one net group (`NetTlsAccept` and the datagram requests join the `Net` group; the `Datagram` group, `datagram_group!` and `slot::Datagram` removed). 169 tests, Miri clean in both models. Log cairn/log/2026-12-09-one-net-slot.md.
- io-free-hosts, uncommitted: `net::std` serves the whole `Net` group (no `Serve<Datagram>` nor `Serve<NetTlsAccept>`); HTTP `CONNECT` through io-http's `http11_connect`; `System` reads `https_proxy` for HTTPS targets (ALPN `http/1.0`, `http/1.1`, `h2`) only. 121 tests, live 8/8 (SOCKS5 and HTTP) against Docker. the-net-module archived, log cairn/log/2026-12-09-http-connect.md.

## Lead decisions on the phase 2 open questions

- MSRV 1.87 for precise capturing in `front`: kept (the family sits at 1.87 to 1.92).
- The async marker is the macro name, `app_async!`: kept (one line form in the body).
- `App::close` with its `for<'x>` bound: kept.
- Buffers: `App::buffers` is public, defaults 4 KiB growing to 1 MiB; an application with large replies (IMAP) sets its own before the first run.
- `run_traits!` takes one capability trait as its bound: kept, libraries already declare `*Io` traits.
- Names `run_traits!`, `READ_CAPACITY`, `READ_LIMIT` kept; `app::Boxed` is doc-hidden.

## Local builds before the push

Manifests keep their git pins (`[patch.crates-io]`); local builds pass `--config 'patch.crates-io.io-free.path="/home/soywod/code/pimalaya/io-free"'`. io-socks is patched by path in io-free-hosts until its repository exists.
