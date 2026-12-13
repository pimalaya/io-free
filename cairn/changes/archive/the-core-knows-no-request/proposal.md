---
cairn: change
id: the-core-knows-no-request
status: landed
created: 2026-12-13
---

# The core knows no request

## Why

io-free holds two things: the machinery running coroutines (driver, pump, vocabularies, layers, the application catalogue, the read buffers) and the requests the family asks of its hosts (`net`, `fs`, `time`, `env`, `process`, `random`, `notify`), 2,431 of its 5,697 lines.

- They move at different speeds. The machinery is settling; the domains keep changing (the-app-catalogue's follow-ups: `FsFileLock`, a wall clock, `ProcessExec` with an environment and stdio). Today every request change is a change of the core, of its spec and of its release.
- Semver is per crate: in one crate, a breaking change of fs is a major for the 12 libraries asking net alone, and two versions in one graph are two incompatible `NetRead`. The same holds for the hosts: a rustls, tokio or zbus major is a major of every host today.
- The machinery names the requests: `vocab!`, `app!`, the pump and the driver use `net::Handle`, `ReadView`, `NetError`, `NetRead`, `NetClose` and `NetFallible`; src/forward.rs implements `Forward` for every request of every domain; src/slot.rs lists every domain's slot.
- Requests of other crates already live outside (io-imap's body, watch and IDLE requests, io-mbox's lock module, android's `NetUrlOpen`), but cannot reach the hooks io-free's own requests use: `Answer::read`, `Answer::viewed`, `forward::copy` and `pump::drain` are private to io-free.
- Now is the cheap moment: nothing of it is on crates.io and no family crate is tagged 1.0.0.

## The layout

Owner, 2026-12-13: one repository per crate, no workspace, no feature naming a domain or a runtime.

| Crate | Holds | Depends on |
| --- | --- | --- |
| io-free | the machinery, no request | nothing |
| io-<id> | the requests of one domain, `no_std` | io-free |
| io-<id>-<host> | one host of one domain, on one runtime or one backend | io-free, io-<id>, what the host needs |

- Domains: io-net, io-fs, io-time, io-env, io-process, io-random, io-notify. The names match their types (`io-net` holds `NetRead`). io-fs, io-process, io-notify and io-time were the io-socket era's crates, retired in 2026: their repositories are reused, history kept, content replaced on master, version 0.1.0 (io-fs 0.0.1 and io-process 0.0.2 are on crates.io; io-time and io-notify never were).
- Hosts: `io-<id>-std` is each domain's blocking host and the base of its others: it holds what every host of the domain shares, and an async host builds on it (net: the view, the profiles, the proxies, the `net_connect` front and the TLS settings, which cannot sit in io-net since io-http and io-socks depend on io-net; time: the clock origin, which the net hosts read for `NetWait` deadlines). A host that is a backend rather than a runtime is named after it (`io-notify-dbus`, `io-notify-zbus`, `io-notify-rust`). The TLS provider stays a feature of the net hosts (`rustls-ring`, `rustls-aws`, `native-tls`): a provider is a choice, not a runtime.
- Each host crate exports `Module<'a>` and `Slot` at its root, so a catalogue reads `app! { net: io_net_std; time: io_time_std; }`. Types keep their names (`NetHostStd`, `TimeHostStd`).
- A library's manifest lists the domains it asks, with no feature to set: io-imap takes io-net, io-time and io-random.

## Scope: what Himalaya needs

Himalaya's catalogue holds net, env, fs, process, random and time, all blocking. The wave moves what its graph needs and stops at Himalaya:

- io-free; the seven domains (io-notify for pimalaya-config's notify module, which its own suite builds);
- io-socks and io-http, then io-net-std, io-fs-std, io-time-std, io-env-std, io-process-std and io-random-std;
- io-oauth, io-pim, io-imap, io-smtp, io-managesieve, io-maildir, io-mbox, io-jmap, io-msgraph, io-gmail and pimalaya-config, then Himalaya.

28 repositories. Not in it: the notify hosts, tokio and smol (planned in async.md beside this file), and every other consumer (neverest, the other applications, io-vdir, io-webdav, io-gcal, io-gpeople, io-gtasks, io-pim-discovery, io-google, pimalaya-tests, linux, android). io-free-hosts stays as it is for them; they keep their Cargo.lock until their own wave, and must not be relocked before it.

## The line

io-free defines no request. It keeps what any request crate plugs into: the driver, the pump, `Io` (`new`, `r#yield`, `peek`), `vocab` (`Request`, `Vocab`, `Yields`, `vocab!`, `capability!`), `forward`, `run`, `app`, `slot::Route` and `buffer`, which takes `Handle` and `ReadView` from `net`: the pump lends host buffers keyed by handle, and that lending is the machinery. The driver keeps its peek states, which the-driver-knows-no-stream measured too costly to move (+9.7 % on a peek).

A guard keeps the line: io-free's CI fails when src/ implements `Request` for a type of its own.

### What the core trades for the names of net

| Today | After |
| --- | --- |
| `Request::refuse(err: NetError)`, the pump failing with `NetOutOfStep` or `NetTooManyStreams` as source | `Request::refuse(why: Refused)` with `pump::Refused { OutOfStep, TooManyStreams }`, which each request turns into its own error: the net requests keep failing with `NetError::Failed`, its source `NetOutOfStep` or `NetTooManyStreams`, moved to io-net, so a consumer's `err.is::<NetOutOfStep>()` stays |
| `NetFallible` (net), `FsFallible` (fs), `Answer::fail::<Q: NetFallible>(NetError)` | `vocab::Fallible { type Error; fn fail }` for every domain, `Answer::fail::<Q>(err: Q::Error)`: call sites unchanged |
| `driver::PeekOrRead` and `read_of`, tied to `NetRead`, `PeekOrRead::new` hidden "for `Io` only" | generic over `Q: vocab::Lend`, a `Fallible` request answered by lending a handle's bytes (`ask(handle)`, `reply(view)`, `view(reply)`), `PeekOrRead::new` documented for request crates: the same code once monomorphized |
| `Answer::filled` (needs `Yields<NetRead>`), `Answer::read` (crate) | `Answer::lend::<Q: Lend>(handle)`; io-net's `NetAnswer::filled` wraps it, so hosts keep `answer.filled(handle, n)` |
| `Answer::received` and `Answer::streamed` (in `net::wait`), `Viewed`, `ViewedOutput` and `Answer::viewed` (crate) | `Viewed` with its fields, `ViewedOutput` and `Answer::viewed` public; `received`, `streamed` and the forwarded wait's `woken` on `NetAnswer` |
| `pump::drain`, `forward::copy` (crate) | `HostBuffers::drain` (provided), `forward::copy` public |
| `App::close`, generated by `app!` over `NetClose` | removed: the pump forgets a stream's buffer and mark when it hands out a request closing it (`Request::closes`), whatever the host answers, which is what `App::close` added; an application closes with `app.run(\|io\| io.close(handle))`, a host's own removal on close becomes harmless, and `NetClose` forwards as a plain owned reply |
| group macros calling `$crate::vocab!` | `vocab!` hands its `$crate` to the group's `@embed`, so a group of another crate embeds with no re-export |
| `slot::Net` and the six other markers, `route!` | one marker per domain crate, `NetSlot`, `FsSlot`, `TimeSlot`, `EnvSlot`, `ProcessSlot`, `RandomSlot`, `NotifySlot`; the core keeps `slot::Route` |
| `io::WRITE_CHUNK` | `io_net::NET_WRITE_CHUNK` |

`AsIs`, `RUN_STREAMS`, `READ_CAPACITY` and `READ_LIMIT` stay.

## The domain crates

Each takes its module out of io-free as it is (io-net: `net` with `connect`, `tls`, `datagram` and `wait`; io-fs: `fs` with `file`, `dir` and `path`), with its `Forward`, `Fallible`, `Lend`, `Route` and `refuse` impls, groups (`net_group!`, `fs_group!`), vocabularies (`Net`, `Fs`, `Time`), capability traits (`NetIo`, `NetOpenIo`, `DatagramIo`, `FsIo`, `TimeIo`, `RandomIo`) and errors (`From<ReadBufferFull> for NetError` included), at the crate root or in the submodules it already has.

- Inherent methods on `Io` cannot leave io-free (E0116): each domain's become an extension trait on `Io<V>`, `NetAsk`, `FsAsk`, `TimeAsk`, `EnvAsk`, `ProcessAsk`, `RandomAsk` and `NotifyAsk`. Call sites stay `io.read(..)`; a file imports the trait, which rustc names when it is missing.
- `NetAnswer` on `Answer`: `filled`, `received`, `streamed` and `woken`, the host side of reads and waits.
- io-free's spec moves with them: requests.md and what the delta takes out of buffers.md, driver.md and vocabulary.md, one spec per crate.
- io-free's tests of requests move with them (tls, datagram, fs, random). io-free keeps its own on test requests of their own, which also proves that a request crate of a third party works; a dev-dependency of io-free on io-net would be a cycle.
- No domain depends on another: they cite each other in docs only.

### What the spike settled

Scratch spike of 2026-12-13, three crates (a core, a requests crate, an application) built under io-free's devshell:

- A group macro of the requests crate embeds through the core's `vocab!`, which hands it its `$crate` as a token tree.
- `Route` and `Fallible` impls sit in the requests crate: local types, foreign traits, no orphan error.
- Extension-trait methods on `Io<V>`, plain, `-> impl Future` and `async fn`, called from a library coroutine generic over `V`, keep it `Send` for every `V`, which `run_traits!` needs. Control: an `Rc` held across an await in the trait's `async fn` fails that bound.

## The consumers' recipe

Mechanical, for each library, pimalaya-config and Himalaya:

- Cargo.toml: io-free-hosts out; each domain asked (`io-net`, `io-time`, ...) and each host used (`io-net-std` with its TLS provider, ...), pinned by git in `[patch.crates-io]` as io-free is.
- Paths: `io_free::net::*` to `io_net::*` and so on per domain; `Handle` and `ReadView` to `io_free::buffer`; `NetFallible` and `FsFallible` to `io_free::vocab::Fallible`; `slot::Net` to `io_net::NetSlot`; `io::WRITE_CHUNK` to `io_net::NET_WRITE_CHUNK`; `group io_free::net_group` to `group io_net::net_group`; `io_free_hosts::net::std` to `io_net_std`, `io_free_hosts::net::view` to `io_net_std::view`.
- Methods: import the `*Ask` trait of each domain a file asks, and `NetAnswer` where a host fills a buffer.
- `App::close(handle)` becomes `app.run(|io| io.close(handle))`: 13 calls in this wave (io-smtp 8, io-imap 4, io-managesieve 1, plus their docs), none in Himalaya.

No behaviour changes: `App::close` goes, its effect stays.

## How the wave runs

Waves in dependency order, each crate green, reviewed and committed before what depends on it starts. I drive and commit; agents work in parallel on disjoint repositories, git read-only, each on a written brief, each port reviewed by a fresh agent before its commit. Everything is recorded in journal.md beside this file.

| Wave | Repositories | Who |
| --- | --- | --- |
| 0. Baselines | the harness figures (peek, `read_until`, read, write, io-smtp NOOP), every suite's count, Himalaya's reference binary and `--json` command lists; clone io-fs, io-process and io-notify | me |
| 1. Core and net | io-free and io-net together: io-net is the only user of `Lend` and `Viewed`, so the hooks are proved on it before anything else moves | me |
| 2. Domains | io-fs, io-time, io-env, io-process, io-random, io-notify; io-socks and io-http | 2 agents |
| 3. Hosts | io-net-std; io-fs-std, io-time-std, io-env-std, io-process-std, io-random-std | 2 agents |
| 4. Libraries | io-oauth and io-pim; io-imap; io-smtp and io-managesieve; io-maildir and io-mbox; io-jmap, io-msgraph and io-gmail; pimalaya-config | up to 6 agents |
| 5. Himalaya | catalogue, imports, tests, the `--json` comparison with the reference binary | me |
| 6. Push | in dependency order, relocking each on the pushed revisions, CI green | me, with the owner |

Branches: io-free and every io-<id> and io-<id>-<host> on master, the libraries, pimalaya-config and Himalaya on `coroutine-v2` (ruling of 2026-12-08). Until wave 6, crates take each other by path in a local `[patch.crates-io]`, never committed; the committed manifests carry the git pins.

## Gates

- io-free: the whole suite under Miri in both aliasing models (the driver, the pump and the macros change); the allocation guard on test requests (see "The driver and the pump allocate nothing"); the guard of the line.
- The harness of the-driver-knows-no-stream, moved onto io-free and io-net: peek, `read_until`, read and write within A/A noise of wave 0's figures, io-smtp's NOOP once io-smtp is ported.
- Every crate: its suite green and unchanged in substance, clippy clean, `cargo fmt`, its feature combinations building (io-net-std's TLS providers alone and together).
- Himalaya: its suite, every feature set it builds, and `--json` outputs identical to the reference binary on the command lists (local Maildir and the loopback testbed), or each difference explained.

## Stop rules

A night ends on a clean point, reported in journal.md, when:

- Miri fails in the driver or the pump and the cause is not found within the session;
- the harness moves past its A/A noise;
- Himalaya's output differs without an explanation;
- a question comes up that this proposal does not settle and whose answer cannot be undone cheaply.

## What the owner provides before the go

1. Git, for this wave: clone io-fs, io-process and io-notify; signed commits on the branches above (the gpg agent unlocked for the night); whether wave 6 pushes on my own or waits for you.
2. GitHub: io-time unarchived; the repositories io-net, io-env, io-random, io-net-std, io-fs-std, io-time-std, io-env-std, io-process-std and io-random-std created (needed at wave 6 only).
3. Nothing live: tests on scripts, loopback and local stores; CI-only live suites as before.

## Risks

- 28 repositories in one wave: a crate left behind cannot build against the others, and the consumers outside the wave must keep their locks until theirs.
- `async fn` in a public trait warns (`async_fn_in_trait`): allowed, as for `ServeAsync`.
- A change of `Request` in the core touches every domain crate; the core is settling, and the-driver-knows-no-stream is the only change in flight on it.
- More repositories to keep: each with its CI, cairn, flake and release, most of them quiet once the wave is done.

## Rulings

Owner, 2026-12-13:

- The layout above: io-free, io-<id> per domain, io-<id>-<host> per runtime or backend, no domain or runtime feature (replacing a single requests crate with a feature per domain).
- Names `NetAsk` and its siblings, `NetAnswer`, `Lend`, `Fallible` and `Refused`, as written.
- `App::close` replaced by the pump forgetting closed streams.
- Now, before family-migration's step 2 (the merge to master and the 1.0.0 tags).
- Scope: what Himalaya needs, through its integration; existing repositories cloned and rewritten on master.
- Nothing starts before the owner's go.
