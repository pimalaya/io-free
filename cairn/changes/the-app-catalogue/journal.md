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
- io-free 3bc6759: one net slot, one net group (`NetTlsAccept` and the datagram requests join the `Net` group; the `Datagram` group, `datagram_group!` and `slot::Datagram` removed). 169 tests, Miri clean in both models.
- io-free-hosts 1d85c50: `net::std` serves the whole `Net` group; HTTP `CONNECT` through io-http's `http11_connect`; `System` reads `https_proxy` for HTTPS targets (ALPN `http/1.0`, `http/1.1`, `h2`) before `all_proxy`, never `http_proxy`. 121 tests, live 8/8 (SOCKS5 and HTTP) against Docker. the-net-module archived.
- io-http 3f87dde: examples and scripted module name the requests the `Net` group gained.
- io-oauth 8b3e4f7: `Oauth20Run`, `Oauth20Session` (lent `HttpLayer`, profile stamped through the request params); `std` only gates random generators and the redirect listener. 122 tests.
- io-msgraph 128061c: `MsgraphRun`, `MsgraphSession`; `raw` and `page_get` stay coroutines run with `app.run` (`run_traits!` takes no generics). 194 tests.
- io-jmap 93ef78e: `JmapRun`, `JmapClientState`. 313 tests.

- io-smtp f965807: `SmtpRun`, `SmtpSession`; a failed start closes its stream; empty SCRAM nonce refused (`NonceEmpty`); live tokens minted through `Oauth20Run`. 413 tests.
- io-managesieve f58331f: `ManagesieveRun`; the SCRAM nonce is drawn from the catalogue's random module. 184 tests.
- io-webdav 604aef0: `WebdavRun`, `WebdavSession` (with a `redirect_decide` policy). 352 tests.
- pimalaya-config 12d684f: loading as a coroutine, `SecretResolver`, `Notification::send`, `net` feature with the family's TLS and proxy tables projected onto `NetView` (partly reverses ruling A1 of 2026-11-20, which had each binary repeat its TLS table: the plan put these shapes in config). 76 tests.
- io-imap 469f2f4: `ImapRun`, `ImapBodyRun` (bodies through a catalogue module), `ImapWatchRun`, `ImapSession`, a tag module; empty SCRAM nonce refused before connecting. 574 tests.
- io-gtasks e48cb1b, io-gcal 87141c5, io-gpeople 105a317, io-gmail 36dfa67: `*Run` over `*Session`; `raw` and Gmail's `batch` stay coroutines.
- io-pim-discovery ebb24b3: `DiscoveryRun`, `DiscoverySession` (HTTP and DNS profiles); the compose orchestrator takes the application's runners. 123 tests.

- io-free-hosts 72cda6c: deadlines per profile (`NetProfileView` connect, read, write overrides); io-pim-discovery 5dbb4c6 gives DNS its 10 s connect back, config 26c6d69 follows.
- io-vdir 349bb00, io-maildir 722c118, io-mbox 43ab795: `*Run` over the fs module. io-mbox ships its lock module (`fs: io_mbox::lock::host;`, owning `FsHostStd` so locks share its descriptors) and a `MboxLocksAbort` request after a failed write; `skip_sync` and `entry_read_many_par` go (no application used them).
- mml ab125d9, comodoro 36aab9c: configuration and hooks on the catalogue; comodoro's hook commands stay children of the server built from `argv()` (they inherit stdio and get variables as environment, which `ProcessExec` cannot carry).

- sirup a43ee2f: sessions on the catalogue, one TLS profile per protocol; upstream reads wait at most 90 s, the session open included.
- io-imap 314429d: the SCRAM nonce doc says the caller draws it.
- ortie c7f3b07: OAuth commands on `Oauth20Run`; an account naming no ALPN offers `http/1.1` (so `https_proxy` applies), `alpn = []` no longer turns ALPN off; the device wait keeps polling through network errors (io-oauth's ruling), so `auth resume` against an unreachable endpoint waits until the code expires.
- io-free-hosts 880ffdd and comodoro 6a86230: `notify::rust` for macOS and Windows (not cross-compiled here: no target installed), chosen per target.
- journal: not touched. It holds the owner's uncommitted work (92 staged files since its initial commit, Cargo.toml changed 2026-11-04).

- unfog 1491102: CalDAV and vdir on the catalogue; a CalDAV net view leaked once per distinct setting for the process.
- cardamum c59a021, calendula 46fdf35: backends on the catalogue, one `App` per backend beside the library's session; the HTTP hosts and their pumps go.

- linux bbe7790: discovery on one `app!` (net, env), one `AppConfig`, a direct DNS profile; no pump nor host left. 9 tests.
- neverest 69ba0b7: one `App` per pool client; IMAP bodies through a body module, the `App` rebuilt around each streamed command for the borrowed sink. 806 tests.
- himalaya 370de9d6: one catalogue, one net profile per backend, secrets resolved once; 2,030 lines of hosts and glue removed. 937 tests.
- carillon 9a2c859: one `App` per connection with its own net (silence, shutdown), time and watch modules; credentials stay resolved per attempt (daemon spec, owner fix CRL-1: OAuth tokens expire), only the proxy password once per session; the `AUDIO` alarm sound hint is gone. 250 tests, oracle identical.

- android 7c915b3e: the bridge on one `app!` over its own net module (the Java transport, a `NetUrlOpen` request keyed by URL), io-imap's tag and body modules; IMAP and SMTP on the extension traits; HTTP backends and discovery keep a layer coroutine of their own (io-http's `HttpSend` has no slot). 771 tests, `cargo ndk` check green. The owner's 5 uncommitted cairn files there left untouched.

## Owner rulings after the run (2026-12-09)

- No user-visible break: the change is internal machinery, every behaviour stays what it was. The environment's proxy is the old one for every connection (first of `all_proxy`, `ALL_PROXY`, `https_proxy`, `HTTPS_PROXY`, old `no_proxy` and loopback rules): io-free-hosts fe5300a.
- Owned views (no `Box::leak`): io-free 84df986 (`App::new<'c>`, `FromConfig` for `Arc<T>`), io-free-hosts fe5300a (`NetHostStd` from `Arc<NetView>`).
- SCRAM: the coroutine itself yields `RandomBytes` when it has no nonce, the same in io-imap, io-smtp and io-managesieve.
- A Basic user-id holding a colon stays refused (RFC 7617 §2): a bug fix, not a break.
- Kept, with the owner's earlier rulings: the device wait polling through network errors (io-oauth audit 2026-12-06).
- Also restored: carillon's alarm sound (`NotifySendParams::sound_name`), exact non-UTF-8 configuration paths (`FsPath` for `FsFileRead` and `FsPathMeta`, pimalaya-config 1db01d3), a non-Unicode proxy variable failing again (`EnvGetError`).

## No user-visible change, applied

- io-imap d12d5e1, io-smtp 7d37c57, io-managesieve 1a85505: the SCRAM coroutine draws its nonce (`RandomBytes`); bounds named `*RunIo`.
- Libraries follow the core (owned views, `FsPath`): io-oauth 47dcc4d, io-jmap 1ef14aa, io-msgraph 84ab2a8, io-webdav 09fed30, io-gcal 346ef0a, io-gpeople 0ce4230, io-gtasks c0cf94c, io-gmail 6aa9bed, io-maildir c6090e8, io-mbox 10966b6, io-vdir dc79deb, io-pim-discovery b486adb.
- Applications, each with a cairn log 2026-12-09-no-user-visible-change: neverest b39bd71, himalaya ed28f1dd (SMTP proxy password at the send again), ortie 21634de (`alpn` as before), sirup 8482c8e (60 s reads at open, 90 s keepalive), linux 2141e9e, carillon 2a096db (alarm sound, proxy password per connection), comodoro c163976, mml cd53fdb, calendula 16714f4, cardamum e5ee588, unfog 9af0416 (refused proxy URL as the error itself, no password command for a refused table), android 8f86cedb.
- io-free-hosts a7537cc (`profile_add`, a TLS handshake waiting the connect timeout else the read timeout as pimalaya-stream did, async random), io-oauth be127bd (`Host` with its default port as 0.8.0), himalaya dc19564b (no host of its own: the SMTP profile joins `net::std` at the send).
- Still different, to rule: proxy error texts are capitalised (family message rule) and describe a malformed URL with io-free-hosts' own parser instead of the url crate's words; sirup's ManageSieve `repl` refuses a socket path that is not UTF-8 (`ManagesieveSessionTransport::Unix` holds a `String`); unfog jumps from pimalaya-stream 0.4.1, so it also gets the proxy hardenings calendula and cardamum already list as security fixes (an `https://` proxy refused, URL credentials percent-decoded, a SOCKS5 user without password refused, a malformed variable failing instead of trying the next).

## Left for the owner

- Push, in order: io-free, io-socks (once its GitHub repository exists), io-free-hosts, io-http, io-oauth, the other libraries, pimalaya-config, the applications; relock each on the pushed revisions (every lock holds local path entries).
- io-proxy's deprecation README and archive; pimalaya/stream's `coroutine-v2` deleted and the repository archived; io-free's `coroutine-v2` deleted.
- journal, ported once its pending work is committed.

## Follow-ups noted

- The environment's proxy, ruled by io-free-hosts: IMAP, SMTP and ManageSieve read only `all_proxy`, HTTPS targets `https_proxy` before `all_proxy`; before, every backend read `all_proxy` then `https_proxy`. A user relying on `https_proxy` alone for IMAP now connects directly (himalaya, neverest flag it BREAKING). To rule.
- `app!` takes no `cfg` per line: applications repeat their catalogue per feature set (himalaya, sirup, carillon, unfog).

- `App<'a>` borrows its configuration, so an application keeping an `App` beside a long-lived session (REPL, MCP, workers) `Box::leak`s its `NetView`: neverest once per run, unfog once per distinct setting, cardamum and calendula once per backend build (again after a REPL failure), the proxy password inside never zeroized. Root fix to rule: `App::new<'c>(&'c C)` decoupled from the modules' `'a`, a `FromConfig` for `Arc<T>`, and `net::std` viewing an `Arc<NetView>`, so an `App<'static>` needs no leak; every application then swaps its `AsRef<NetView>` for `AsRef<Arc<NetView>>`.

- comodoro's lock carries serde_json 1.0.154 (RUSTSEC-2026-0649, -0650) and a yanked serde 1.0.229, already there before: relock fixes both.

- File locks are I/O: io-free could ask them (`FsFileLock`) of `fs::std`, so io-mbox would not ship a module of its own.
- io-free has no wall-clock, pid or hostname request: io-mbox takes `now`, io-maildir takes a `MaildirUnique` drawn by the application.
- `ProcessExec` carries no environment and no inherited stdio.

- SCRAM nonce: io-smtp and io-imap refuse an empty nonce, io-managesieve draws one from the catalogue's random module. Align.
- carillon loses its notification sound: `NotifySendParams` carries only summary and body.
- DNS of io-pim-discovery follows the application's profile 0 (and its proxy) unless the application maps a direct profile; per-profile timeouts being added to io-free-hosts.
- io-smtp's server requests have no `Route`, so its server session runs on its own vocabulary, not on `app!`.

- io-http callers offer no ALPN on their TLS endpoints, so the net module's `https_proxy` path is unused until they offer `http/1.1`.
- `http_layer` cannot stamp a `NetProfile`: io-msgraph wrote its own small pump for it; io-oauth carries the profile in its request params. Give io-http one way.
- `run_traits!` takes no generic methods.
- io-http defines no slot for `HttpSend`, so an application with a platform HTTP stack (Android) cannot plug an HTTP module into `app!`; it keeps running the coroutines over its own vocabulary.
- Manifests now patch io-socks by git (`pimalaya/io-socks`), which does not exist yet: the owner creates the repository, then every lock is relocked.
- io-time is still on io-socket (pre io-free), outside this change.

## Lead decisions on the phase 2 open questions

- MSRV 1.87 for precise capturing in `front`: kept (the family sits at 1.87 to 1.92).
- The async marker is the macro name, `app_async!`: kept (one line form in the body).
- `App::close` with its `for<'x>` bound: kept.
- Buffers: `App::buffers` is public, defaults 4 KiB growing to 1 MiB; an application with large replies (IMAP) sets its own before the first run.
- `run_traits!` takes one capability trait as its bound: kept, libraries already declare `*Io` traits.
- Names `run_traits!`, `READ_CAPACITY`, `READ_LIMIT` kept; `app::Boxed` is doc-hidden.

## Local builds before the push

Manifests keep their git pins (`[patch.crates-io]`); local builds pass `--config 'patch.crates-io.io-free.path="/home/soywod/code/pimalaya/io-free"'`. io-socks is patched by path in io-free-hosts until its repository exists.
