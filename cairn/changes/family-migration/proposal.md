---
cairn: change
id: family-migration
status: active
created: 2026-12-05
---

# The other io-* crates onto io-free

## Why

io-smtp and io-imap run on io-free (their `coroutine-v2` branches), and the owner ruled on 2026-12-05 that applications are io-free hosts using no std client (io-pim cairn/changes/backends-with-their-own-network). Every other io-* crate still has a coroutine model of its own. This plan, a read-only survey of 2026-12-05 (no build, no git), says crate by crate what the move is, in which order, what it needs first, and how each step is checked. It is a draft awaiting the owner's rulings (section 4); nothing in it is started.

Counting: "prod" is src/**/*.rs without the inline test modules, docs and blanks included (io-imap's report method). [M] is measured, [E] estimated. One unit is one io-imap-sized port: 17,839 lines of client code plus 10,768 of unit tests, done in a day with one controller and parallel agents, code −16.6 %, tests −25 %, 14 of 457 tests renamed or removed with reasons, 7 defects found by the fresh review.

Out of scope: io-time (retired), io-sasl (no I/O: io-imap and io-smtp use its `SaslCoroutine` unchanged), the server sides of io-imap, io-smtp and io-webdav (own state machines), journal (stale pins), linux-old and m2m (dormant).

## 1. The crates [M]

| Crate | Model today | Prod | Tests (inline + tests/) | Std client | I/O | Family deps | Consumers | Capabilities it could serve |
|---|---|---|---|---|---|---|---|---|
| io-http 0.9 | `HttpCoroutine`, `WantsRedirect`, 8 coroutines | 3,692 | 1,614 + 1,835 | `HttpClient`/`HttpClientAsync` pair, `HttpClientStd` | net | none | 24 files in 9 io crates embed `Http11Send`; neverest, cardamum, calendula, unfog drive it; carillon; Android | none |
| io-proxy 0.3 | `ProxyCoroutine`, exact-length reads | 1,228 | 467 + 125 | `connect_http`, `connect_socks5` | net | none | pimalaya-stream src/proxy.rs | none |
| io-managesieve 0.6 | own trait, 21 coroutines | 5,751 | 2,572 + 795 | macro pair `ManagesieveClient`/`Async` with `run` | net, connect, STARTTLS | io-sasl | Himalaya src/sieve (1,182), sirup | none |
| io-oauth 0.8 | inherent `resume` per coroutine | 4,739 | 1,261 | `Oauth20ClientStd` (listener, clock, randomness, sleep) | HTTP | io-http | ortie, himalaya, neverest, cardamum, calendula, carillon, Android | none |
| io-webdav 0.14 | `WebdavCoroutine`, 40 | 14,130 | 1,345 + 9,659 | `WebdavClientStd` | HTTP | io-http | neverest, cardamum, calendula, unfog, carillon, Android | calendar, contacts, collections |
| io-jmap 0.11 | `JmapCoroutine`, 49, SSE | 16,258 | 3,730 + 3,224 | `JmapClientStd` | HTTP, several authorities, SSE | io-http | Himalaya src/jmap (7,286), cardamum, calendula, carillon, Android | `mail.submit`, `mail.submit.copy`, `mail.message.add`, then the rest |
| io-msgraph 0.11 | `MsgraphCoroutine`, 72, `$batch` | 13,928 | 2,913 + 4,345 | `MsgraphClientStd` | HTTP | io-http | Himalaya src/msgraph (4,519), neverest, cardamum, calendula, carillon, Android | `mail.submit`, copy in Sent only, `mail.message.add`, more |
| io-gmail 0.10 | `GmailCoroutine`, 67, history poll | 7,488 | 40 + 2,877 | `GmailClientStd` | HTTP | io-http | Himalaya src/gmail (8,119), neverest, carillon, Android | `mail.submit`, copy by labels, `mail.message.add`, more |
| io-gcal 0.6 | own trait, 40 | 8,043 | 1,919 + 5,435 | `GcalClientStd` | HTTP | io-http | neverest, calendula, carillon, Android | calendar, collections |
| io-gpeople 0.9 | own trait, 26 | 6,491 | 1,157 + 1,726 | `GpeopleClientStd` | HTTP | io-http | neverest, cardamum, carillon, Android | contacts |
| io-gtasks 0.3 | own trait, 16 | 3,234 | 309 + 2,229 | `GtasksClientStd` | HTTP | io-http | Android | tasks (VTODO), collections |
| io-pim-discovery 0.15 | `DiscoveryCoroutine`, 23, a stream pool | 9,257 | 2,626 | five std clients | DNS over TCP, DoH, HTTPS | io-http | Android, linux, its CLI | none |
| io-maildir 0.5 | own trait, 17, batched fs yields, time, pid, hostname | 5,992 | 2,970 + 2,363 | `MaildirClient` | filesystem | none | Himalaya src/maildir (2,468), carillon | `mail.message.add`, more |
| io-mbox 0.2 | own trait, 14, ranged fs, locks, `WantsTime` mid-coroutine, sleep | 6,179 | 3,150 + 1,091 | `MboxClient` | filesystem, locks, clock | none | Himalaya src/mbox (2,934) | `mail.message.add`, more |
| io-vdir 0.3 | own trait, 14, batched fs, randomness | 3,721 | 1,264 + 447 | `VdirClient` | filesystem | none | cardamum, calendula, unfog, journal | contacts, calendar, collections |
| io-pimdir 1.0 | `PimdirCoroutine`, remote and storage seams | 57,868 (engine about 10.2k) | 15,656 + 54,765 | rusqlite client | trade-level seams | none | ten apps; neverest and Android drive its coroutines | none yet |

Backlog bounding the plan: neverest, carillon, sirup and the Android app are still on io-imap 0.12 and io-smtp 0.10; only Himalaya follows `coroutine-v2`. io-http has no cairn/.

## 2. Shared prerequisites (wave 0)

- **P1. An HTTP layer in io-http.** 24 files embed `Http11Send`, five provider send.rs files of 518 to 591 lines differ by 156 to 658 lines, and each HTTP crate names the same byte yields its own way. Proposal [E]: an exchange request `HttpSend` (the request and its `NetProfile`; an owned response), `async fn` HTTP/1.1 and 1.0 sends over the net requests, and an `HttpLayer` answering `HttpSend` with one connection per origin (keep-alive, reconnect) and the redirect policy; the API crates bind `Yields<HttpSend>` only, a host answering HTTP once for all. Streamed bodies (JMAP SSE, blobs up to 256 MiB) need chunk requests on the model of io-imap's `ImapMessageBodyChunk`. Redirects: a value returned, or asked of the host.
- **P2. Filesystem requests.** io-free has no filesystem group; io-maildir and io-vdir share 9 batched variant names, io-mbox uses single paths with offsets, locks and temp files. Option (a): a shared `fs` group in io-free (single-path read, write, ranged read and write, truncate, dir read and create, remove, rename, copy, meta, sync), answered by an `FsHost` in pimalaya-stream, locks staying mbox requests. Option (b): per-crate requests, as today. (a) reverses the earlier ruling that each filesystem crate spells its own requests.
- **P3. Clock, randomness and identity as parameters**, as Himalaya now draws the SCRAM nonce where it builds the credentials: `MaildirUnique { time, pid, counter, hostname }`, vdir names, OAuth PKCE and state, the JWT `iat`. io-mbox asks the wall clock mid-coroutine to judge a dotlock stale (src/lock/acquire.rs, `WantsTime`): a parameter plus io-free's `TimeNow`, or a `TimeWall` request.
- **P4. Host code in pimalaya-stream**: a `TimeHost` (`TimeNow`, `TimeSleep`, interruptible; io-imap's std client answers time itself), an `FsHost` under P2 (a), and a read deadline in `NetHost` (io-imap and Himalaya each add their own).
- **P5. A client trait pair per crate**: io-imap's `ImapClient` let Himalaya keep its adapter on its own host in 22 lines added and 13 deleted. Every port adds the `XClient`/`XClientAsync` pair (io-managesieve's shape).
- **P6. Releases** of io-free, pimalaya-stream and io-pim before wave 2, so ports stop stacking git pins (cargo-deny refuses git sources not allowed).
- **P7. Step E capped**: io-pim's domain coroutines cover the three mail capabilities only, and its size criterion already tripped (986 lines against 900); contacts and calendar `pim` features wait for an io-pim round.

## 3. Waves

Each port follows io-imap's steps: A (read, snapshot tests, clippy, feature builds, the primary consumer's `--json` on a fixed command list), B (core: bounds, exchange, session connect and start), C (the other coroutines, one agent per disjoint set), D (std client on `NetHost` with the trait pair, tests on scripts and loopback, examples, fuzz, docs), E (`pim` feature), F (primary consumer), G (live on the owner's word, fold, log, fresh review per area).

Stop criteria for every crate: S1 a test of master dropped without a written reason; S2 a consumer's suite, `--json` or exit codes differ; S3 client code over +15 % of master, `pim` apart (io-http's layer apart, capped near 800 lines [E]); S4 a behaviour change missing from delta.md, each fix with a test failing on master; S5 io-free's allocation rule broken where a crate has tests/alloc.rs (io-http, io-jmap).

- **Wave 1, in parallel**: io-http (0.25 unit; create its cairn/spec first; the layer; `HttpSendOutput::remaining` goes), io-proxy (0.06; preferably a layer over `NetConnect`, serving hosts that answer only bytes), io-managesieve (0.32; closest to io-imap: session split, STARTTLS injection, AUTHENTICATE through io-sasl, literals framed in the host buffer; Himalaya src/sieve then on its one host).
- **Wave 2, after io-http, libraries only**: io-jmap first as the template (0.81; redirects, several authorities, SSE; a `JmapPimBackend` stating all three mail capabilities, proving the no-roles ruling); then in parallel io-webdav (0.75), io-msgraph (0.74), io-gmail (0.36; history poll on borrowed state and the host clock, as io-imap's watch), io-oauth (0.21; PKCE, state, `iat` as parameters); then io-gtasks as the Google template (0.20), io-gcal (0.54), io-gpeople (0.33), io-pim-discovery (0.38; its stream pool goes).
- **Wave 3, after P2, beside wave 2**: io-maildir (0.40), io-vdir (0.19), io-mbox (0.36).
- **Wave 4, applications as hosts, one at a time** once every crate they use is ported, so a binary never holds two versions: Himalaya, then cardamum, calendula and unfog, then neverest, then carillon, ortie and sirup, then the Android app as its own round.
- **Wave 5, io-pimdir** on the owner's call: its engine (about 0.64 unit) onto io-free requests for both seams; a 2.0, its 1.x API frozen on 2026-11-26.

Totals [E]: about 5.9 units for waves 1 to 3, 0.6 for io-pimdir, plus wave 4; code shrinking 5 to 20 % per crate.

## 4. Open questions for the owner

The rulings of the next section answer 1 to 5, 7 and most of 11, each marked; 6, 8 to 10 and 12 to 16 stay open (16 was added on 2026-12-06, after the rulings).

1. P1: the HTTP layer's shape, the reply's ownership (a copy of each body), streaming requests, the redirect policy. Answered by ruling 1 below; the streaming requests were left to the io-http port, which added them (io-http cairn/log/2026-12-05-coroutine-v2.md).
2. P2: a shared filesystem group (reversing the earlier ruling), batched or single-path. Answered by ruling 2: shared, one request per path.
3. The wall clock: a parameter or a `TimeWall` request. Answered by ruling 3: a parameter.
4. P5: the trait pair added to twelve crates. Answered by ruling 4.
5. Two io-http versions in one binary during wave 2 (cardamum uses four HTTP crates): libraries first, applications in wave 4. Answered by ruling 5 (git pins, nothing published); Himalaya took io-http, io-jmap, io-gmail, io-msgraph and io-oauth together on 2026-12-06, one io-http in its graph.
6. io-pimdir: port at all, and when; its spec requires `#[non_exhaustive]` on `PimdirPushOutcome`, against the family rule.
7. io-sasl stays on `SaslCoroutine` (no I/O): to confirm the full-port ruling does not cover it. Answered by ruling 6.
8. io-proxy: a layer over `NetConnect`, or a coroutine run inside `NetHost`. Answered by the owner on 2026-12-06: a coroutine run inside pimalaya-stream's `NetHost`, so applications change nothing.
9. Whether io-pimdir states capabilities itself (an offline queue as a backend).
10. Step E capped at three capabilities until io-pim grows.
11. Live tests only on the Google, Microsoft and Fastmail test accounts, on the owner's word; io-webdav's tests/icloud.rs targets none of them; no ManageSieve test account is known. Answered by ruling 8 for the three accounts (through CI only); still open: no ManageSieve test account, and io-webdav's tests/icloud.rs.
12. Defect classes to expect, from io-imap's review: bytes past a response answering the next exchange, missing read deadlines, a connection lost mid-response, interruption semantics; HTTP's remaining bytes and keep-alive reuse are the exposed spots. A fresh review per area after C.
13. Active changes to settle or park first: io-webdav the-multistatus-second-pass, io-managesieve local-server-testing, io-oauth live-provider-tests, io-gpeople the-live-night-findings, io-sasl gssapi-protocol-framing, and nine in io-pimdir. Settled on 2026-12-06: io-webdav's speed pass is parked until after its port (it measures code the port rewrites); io-gpeople's remaining task is a release, not code, and does not block the port.
14. Existing `//` comments (806 in io-pimdir, 147 in io-gcal): kept on surviving code, or dropped in the rewrite.
15. Build contention: one controller per crate, fan-out only inside a crate.
16. The TLS name a host verifies, raised by the coherence review of 2026-12-06. io-free cairn/spec/requests.md, "A TLS session names its target and its protocols", says the host SHALL verify the name the upgrade asks, never the one it connected to, and its scenario has a layer tunnel through an HTTP CONNECT proxy itself, then upgrade asking the target's name. pimalaya-stream's `NetHost::tls_upgrade` refuses any name but the host the stream connected to (stream src/net.rs, the `stream.host != host` check; test tests/net.rs `an_upgrade_naming_another_host_is_refused`), so that scenario fails on it: the stream connected to the proxy. For io-free's rule: the certificate is checked against the asked name either way, so verifying it loses no safety, and a layer tunnelling itself (question 8, io-proxy as a layer over `NetConnect`) needs it. For stream's refusal: a coroutine cannot point the verification at a name unrelated to the socket by mistake, and `NetHost` runs its proxies inside `connect`, so its own streams never need another name. Recommended: stream gives way (verify the asked name, whatever the stream connected to) and its test becomes one upgrading a tunnelled stream; io-free's spec stays. Until ruled, a layer tunnelling a proxy itself cannot run on `NetHost`.

## Owner rulings, 2026-12-05 evening

Accepted as recommended, all at once ("Oui à tout"):

1. P1: io-http defines an exchange request `HttpSend` (the request and its `NetProfile`, an owned response) and a layer answering it over the network requests, one connection per origin kept alive; a redirect comes back as a value, never followed by the layer.
2. P2: a shared filesystem group in io-free, one request per path, answered by an `FsHost` in pimalaya-stream; locks stay io-mbox's own requests.
3. P3: the wall clock, randomness and identity are parameters given before the call; no `TimeWall` request.
4. P5: every port adds the `XClient`/`XClientAsync` trait pair with `run`.
5. P6: nothing is published; every crate takes the others by git pins on their `coroutine-v2` branches.
6. io-sasl stays as it is.
7. Git: branches `coroutine-v2` in io-http, io-oauth, io-managesieve, io-jmap, io-msgraph, io-gmail, io-maildir and io-mbox, commits signed, pushes with `--no-follow-tags`, never master. Extended by the owner on 2026-12-06 to io-vdir, io-webdav, io-gcal, io-gpeople, io-gtasks, io-pim-discovery and io-proxy.
8. Live tests through CI only (the crates' existing live jobs, Himalaya's `live` job by `workflow_dispatch`), on the Fastmail, Google and Microsoft test accounts, each night.

The first night aims at Himalaya's own dependencies, one crate finished (green, reviewed, committed, pushed) before the next: wave 0, io-http, io-managesieve, io-oauth, then io-jmap; a stop criterion ends the night on a clean point, reported in the morning.

## Owner rulings, 2026-12-07 (io-smtp review)

Taken while reviewing io-smtp; the io-smtp side is io-smtp cairn/changes/the-owner-review, io-smtp being the reference each other crate follows.

1. Tests: src/ holds only unit tests of private items; a test going through the public API lives in tests/. Each crate's scripted host (src/coroutine/script.rs in io-imap, io-managesieve, io-proxy, io-maildir, io-mbox, io-vdir and io-smtp; src/script.rs in io-http, io-jmap, io-oauth, io-gmail, io-gcal, io-gpeople, io-gtasks, io-msgraph) moves to tests/scripted/ with the tests it drives. Amends family-alignment ruling 13 on the location; the shape it ruled stays.
2. Naming: Std, Tokio and Smol name the runtime of an implementation and qualify its target (`SmtpClientStd`); Async names the calling convention of a trait (`SmtpClientAsync`); a name carries Std only on what needs the blocking std runtime. The connect options hold pimalaya-stream's `Tls` and `Proxy`, which a future async client takes too, so in one round: `ImapClientStdConnectOptions`, `JmapClientStdConnectOptions`, `ManagesieveClientStdConnectOptions`, `SmtpClientStdConnectOptions` to `*ClientConnectOptions`; `DiscoveryClientStdOptions`, `GcalClientStdOptions`, `GmailClientStdOptions`, `GpeopleClientStdOptions`, `GtasksClientStdOptions`, `MsgraphClientStdOptions`, `WebdavClientStdOptions` to `*ClientOptions`. No tokio or smol client now; the client modules leave room for one (client/tokio.rs beside client/std.rs), the prerequisite being an async host in pimalaya-stream.
3. client.rs split by concern where it mixes them (io-smtp, io-imap, io-managesieve, io-http): the trait macro stays in client.rs, the error in client/error.rs, the std client in client/std.rs, the runtime-free connect preparation in client/connect.rs. No re-export.
4. The session companions keep their names (`*SessionOpenError`, `*SessionOpenOptions`, `*SessionOpenData`): open is the whole, connect and start its two halves.
5. A hand-rolled byte search gives way to the `memchr` crate (`default-features = false`): io-smtp and io-http src/scan.rs.
6. Item order is GUIDELINES crate-010 (consts, then the file's own error, each type followed by its inherent then trait impls, tests last); with crate-004's import order and inline-001's module headers, it gets a guard script shared by the family, applied crate by crate as each is touched.
7. io-smtp's server session moves onto io-free, lifting this change's exclusion for it (out of scope line); the io-imap and io-webdav servers stay out.
