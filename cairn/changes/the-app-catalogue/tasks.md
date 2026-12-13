---
cairn: tasks
change: the-app-catalogue
---

# Tasks

Order matters: the spike settles the mechanics before any syntax is frozen, the core lands before the hosts, the libraries lose their clients before io-free-hosts may depend on io-http and io-socks (Cargo refuses the cycle even through optional features), and each application is rewritten once, at the end. Nothing is pushed or published without the owner's grant; the libraries already in production keep their `coroutine-v2` branch.

## 0. Review

- [x] Owner review of this proposal and of the reversed rulings (2026-12-09)
- [x] Record the reversals in io-proxy's and io-free-hosts' cairns as changes pointing here (io-proxy retired-for-io-socks, io-free-hosts the-net-module)

## 1. Spike (a lane outside the branches)

Smallest real path: io-smtp's send and himalaya's send, through a SOCKS5 proxy.

- [x] `Serve<Q>`, `Run`, a minimal `host!` and `app!` on a copy of io-free
- [x] A std net module: `NetHostStd` plus a decision coroutine doing direct and SOCKS5, served through a nested pump on the same `App`
- [x] Prove the borrows: the outer pump holding its coroutine while the nested pump takes `&mut App`, buffers lent through `Answer::buffers`
- [x] `App<'a>` with a borrowed sink, a pool of two `App` on two threads, the `dyn Future` trick keeping one loop per output type
- [x] `RunAsync` over a minimal tokio net module, to fix the trait shapes before they freeze
- [x] Read the compile errors of a missing module, a duplicated group and a wrong module, and judge them
- [x] The macro-free module question, answered (slot form)
- [x] Write what the spike settled back into proposal.md
- [x] Owner rulings: the slot form with the slot written once, no `RunLocal`
- [x] Second pass: the slot form with fronts, typed layers beside the busy mask, out of step per stream
- [x] Owner rulings on async nesting (`Box::pin` per front run) and out of step per stream; no busy mask
- [x] Owner ruling on the names: `NetConnect` and `NetOpen`

## 2. io-free

- [x] `Serve<Q, V>` and `ServeAsync<Q, V>` (each with its provided `front`), `Run` and `RunAsync`
- [x] `host!`, exposed: superseded by the slot form, a module being plain Rust (`Module`, `Route`, `Slot` and two aliases)
- [x] `app!`: the flat catalogue, `App<'a>`, `AppModules`, `AppVocab`, `AppYield`, `AppOutput`, `App::new(&config)` bounded by each module's view (`FromConfig`), `impl Run`, coroutine-backed modules through a nested pump with no busy mask; `app_async!` for `impl RunAsync`, one `Box::pin` per front run
- [x] Read buffers sized by the application (`App::buffers` public, `READ_CAPACITY` and `READ_LIMIT` defaults)
- [x] `App::close`, closing a stream and clearing its out-of-step mark
- [x] `run_traits!`, generating a library's `*Run` and `*RunAsync` extension traits
- [x] `NetOpen`, `Io::open` and `NetOpenIo`, in the `Net` group, beside `NetConnect`
- [x] `EnvGet` and `NotifySend`, with their forwards; the `Time` group
- [x] Fix the `NetProfile` doc (TLS only)
- [x] Tests (tests/app.rs, tests/app_async.rs, tests/run_traits.rs, a catalogue guard in tests/allocations.rs), Miri in both models
- [x] README and src/lib.rs header on the new model; spec folded; log; CHANGELOG
- [x] One net slot, one net group: `NetTlsAccept`, `NetBind`, `NetSendTo` and `NetWait` join the `Net` group in `slot::Net`; the `Datagram` group, `datagram_group!` and `slot::Datagram` removed, so one net module owns every handle

## 3. io-free-hosts

- [x] `Serve` for every host; modules declared with `host!`: `net::std`, `fs::std`, `process::std`, `time::std`, `random`, `env::std`, `notify::*`
- [x] `NetHostStd` built from the net module's view: TLS per profile, timeouts; no constructor argument left for an application to pass
- [x] The net decision coroutine: direct, SOCKS5 (io-socks), HTTP `CONNECT` (io-http), `System` through `EnvGet`, `no_proxy` as a pure function, then `NetTlsUpgrade` to the target; URL and environment parsing taken back from ccb8bfb src/proxy/
- [x] The net module's view type (profiles: TLS, proxy, credentials as `SecretString`)
- [x] Notify backends by feature: `notify::dbus` (libdbus, `vendored`), `notify::zbus` (blocking and async), `notify::rust` for macOS and Windows; Android supplies its own
- [x] Live proxy tests (Docker SOCKS5 and HTTP proxies) through `app!`, never against a real account
- [x] Spec, log, CHANGELOG

## 4. Protocol crates

- [x] io-socks: new crate from io-proxy's `socks::v5` (no_std, `socks5_connect`, credentials zeroized), tests, CI on the family workflow, cairn, README on io-free's shape (local repository a023914)
- [x] io-socks: the owner creates the GitHub repository (pimalaya/io-socks exists, empty, checked 2026-12-13)
- [x] io-http: `http_connect` from io-proxy 6d05b53 (on `http11_headers_read`, `HttpAuthBasic`); `url` made optional so that `http_connect` builds without it; client/std.rs and the pimalaya-stream dependency removed; `HttpRun` and `HttpRunAsync` generated; re-pinned on io-free master
- [ ] io-proxy: deprecation README pointing at io-socks and io-http, the repository archived after the wave; its local commits never released (left for the push, with the owner); deprecation approved by the owner on 2026-12-13
- [x] io-imap, io-smtp, io-managesieve, io-oauth and every other crate with a client: std clients removed (with their `tls` and `proxy` options), `*Run` and `*RunAsync` generated, session state as a no_std value, re-pinned on io-free master; io-smtp's uncommitted port folded in first
- [x] `HttpAuthBasic::new` callers fixed (calendula src/caldav/client.rs:275, cardamum src/carddav/client.rs:304, io-oauth src/client/std.rs:216, linux-old src/sync/connector.rs:453, neverest src/dav/auth.rs:25, io-jmap tests/stalwart.rs:25, io-webdav tests/common/mod.rs:81 and examples/list_calendars.rs:36)
- [x] Each crate: spec, log, CHANGELOG

## 5. pimalaya-config

- [x] `duration` pure no_std
- [x] Config loading as a coroutine (`FsFileRead`, `EnvGet`), TOML parsing and deep merge pure
- [x] `Secret::Command` as a coroutine yielding `ProcessExec`, resolved once before any session
- [x] Notifications through `NotifySend`
- [x] The family's proxy and TLS configuration shapes and their projection onto the net module's view, replacing himalaya/src/proxy.rs and carillon/src/config/proxy.rs
- [x] Spec, log, CHANGELOG

## 6. Applications

One rewrite each: `app!`, `App::new(&config)`, controllers on `app.run` or the extension traits, pump loops, host construction and proxy glue removed, pins moved from pimalaya-stream to io-free-hosts.

- [x] himalaya first, as the reference
- [x] neverest, with its pool as N `App`
- [x] calendula, cardamum, carillon, comodoro, ortie, sirup, unfog, mml
- [ ] journal: holds the owner's uncommitted work, left untouched; the owner waits before porting it (2026-12-13)
- [x] android and linux, the origin of this change
- [x] Each: cairn, CHANGELOG

## 7. Close

- [ ] pimalaya/stream's remote `coroutine-v2` deleted and the repository archived, once no pin remains; pimalaya-stream deprecated on crates.io at the next release
- [ ] io-free's `coroutine-v2` branch deleted, with the owner
- [ ] Log and archive this change

## Out of this change

- io-time stays on io-socket, set aside by the owner on 2026-12-13.
