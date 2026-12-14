---
cairn: change
id: the-core-knows-no-request
part: journal
---

# Journal

## 2026-12-13

- Owner's go, with (a) for `Viewed`'s peer (kept as `Option<SocketAddr>`, a message coming from a peer). Grants for this session: clone, unsigned commits on the wave's branches, path patches while testing; the owner's pending edits committed signed first (io-free, io-socks, io-http, io-free-hosts, io-smtp, io-maildir, io-mbox, io-jmap, io-msgraph, io-gmail, pimalaya-config, Himalaya, io-time, io-pim's .gitignore). No push granted.
- Cloned io-fs (96cfd6c), io-process (9c9b273), io-notify (a2be411) on master; io-time was local (f664bfc). The owner's own note in family-migration's tasks (io-time set aside on io-socket) predates the ruling reusing io-time for the time domain.
- Himalaya's reference: `coroutine-v2` at 8d17c78f, its Cargo.lock pinning pushed revisions, so the reference binary is rebuilt from it at wave 6.
- Harness baseline (target/split-bench, ext4, core 12, the-driver-knows-no-stream's bench with the params patterns updated to structs), instructions per iteration, two copies of one build:

| Case | base-1 | base-2 |
| --- | --- | --- |
| peek | 286 | 286 |
| until | 483 | 483 |
| read | 464 | 465 |
| write | 610 | 611 |
| io-smtp NOOP | 1898 | 1897 |
- Wave 2, core: io-free's src/ holds no domain module; `Handle` and `ReadView` in buffer, `Fallible`, `Lend`, `Refused`, `Answer::lend`, `Answer::fail` on `Fallible`, `Viewed` public, `HostBuffers::drain` provided, `PeekOrRead` over `Lend`, `Io::peek` in io, `forward::copy` public, slot keeps `Route` alone, `App::close` gone. The core builds, clippy and rustdoc clean, unit tests green; the CI job `line` refuses a `Request`, `Fallible`, `Lend` or `Route` implemented in src/.
- Wave 2, io-net: created at ~/code/pimalaya/io-net (no git yet), the net modules moved as `io_net::*`, `NetAsk`, `NetAnswer`, `NetSlot`, `NET_WRITE_CHUNK`, `NetYielding`; `From<Refused> for NetError` keeps `NetOutOfStep` and `NetTooManyStreams` as sources; the forwarded close goes through `owned`. Built clean on first compile, the hello example and its README test run. Spec: streams, tls, push, layers; log bootstrap. Local path patch in .cargo/config.toml (gitignored).
- The suite's port (io-free on test requests of its own, net cases into io-net) is with an agent.
- Harness on io-free plus io-net (the NOOP case waits for io-smtp at wave 5): first build peek 294, until 491, read 471, write 608, against 285, 483, 465, 611 in the same session: +9, +8, +6, -3, past the A/A noise of 1. Bisected to the pump forgetting a closed stream: `ReadBuffer::remove` became a second caller of `shrink`, which LLVM then kept out of line, so every consume paid a call (perf record: `shrink` as its own symbol, 1.1%). Moving the removal out of the loop, to the next resume or a cold function, did not help. Split `shrink` into its check, inline, and its body, cold and out of line: peek 271, until 468, read 447, write 607 (two copies, ±1), under the baseline everywhere.
- Waves 3 started early, the core's API settled: one agent on the six domain crates, one on io-socks and io-http; wave 4 waits on them (io-net-std asks io-env's `EnvGet` and runs io-socks and io-http).
- Himalaya's reference binary: `git archive` of `coroutine-v2` 8d17c78f into io-free/target/himalaya-ref, built `--locked` in release. Its `--json` outputs are taken at wave 6 beside the new binary's, both against the same loopback testbed (dovecot from .linux-prototype's testbed/serve.sh, ports 11143) and the same local Maildir, so the comparison shares one server state.
- Suites: io-free 140 tests on test requests of its own (tests/common), io-net 85. Miri, both aliasing models: io-free and io-net green (446 tests), then io-free again after the review's fixes (280). The review (fresh agent) found no serious defect; fixed: `Yielding::new` public and documented, `drain` forwarded through `&mut B`, the shared mark of `ReadBuffer` and `ReadBufferNone` documented and specified, CHANGELOG entries of moved items pruned; two regression tests added, each failing without the pump's removal (a pump dropped with its close handed out, a close failed below a layer).
- io-socks 0f0cdd2 (master) and io-http 69ac7fa (`coroutine-v2`) committed, reviewed by a fresh agent (no code defect; stale spec and CHANGELOG wording fixed). Their Cargo.lock files (and io-http's fuzz/Cargo.lock) stay uncommitted: they record the local path patches, relocked on the pushed revisions at wave 7.
- io-free e8e9ac2 and io-net (8ba501d init, 1212ff2) committed.
- Wave 3A: the six domain crates, reviewed by a fresh agent (nothing serious; fixed: the released 0.0.x sections restored in the changelogs of io-fs, io-process, io-time and io-notify, io-time's allocator sentence, the test-history sentences of the io-time and io-process logs). Committed: io-fs 2041663, io-time 7e00295, io-process 690fc8a, io-notify f7e6ad3 (each replacing the old model), io-env 3515a5c and io-random f1ae4f9 (each after an empty init commit). Deliberate additions kept for the owner to rule on: `Fallible` on `TimeSleep`, `EnvGet`, `RandomBytes` and `NotifySend`; `time_group!`.
- Worth keeping from the old models, for later changes (not this wave): io-process 0.0.2's environment, working directory and stdio settings, pipelines and shell expansion (proposal's "ProcessExec with an environment and stdio"); io-time's `sleep_until` on an absolute time.
- Wave 4D: io-fs-std, io-time-std, io-env-std, io-process-std, io-random-std, reviewed by a fresh agent (nothing serious: code byte-identical to io-free-hosts' modules beside paths and slots, test counts kept). Fixed: io-process-std's catalogue scenario had no test (only the example ran it), now tests/process.rs runs an `app!` line; `TimeHostStd::origin`, added by the agent for async.md's shared clock, removed: async.md's decision 2 (one `Instant` per process) is not ruled, and a public accessor would commit to one origin per host before it is. Committed: io-fs-std 0867553, io-time-std 5a2459a, io-env-std 0fe0d7e, io-process-std 731fe55, io-random-std c2eb149, each after an empty init commit, Cargo.lock left out.
- Note for async.md: io-env-std documents a host of another runtime reading the environment through `EnvHostStd::get`, where async.md plans io-env-std serving `ServeAsync` itself as io-random-std does.
- Wave 4C: io-net-std written (98 tests carried over, the same functions; rustls held at 0.23.46 in its Cargo.lock because 0.23.49 deprecates `ClientConfig::builder` and the ring provider under `-D warnings`: the relock of wave 7 keeps the pin or migrates in a change of its own; the provider configs made public for the async hosts). Under review.
- Wave 5 launched on the uncommitted io-net-std (the libraries need only its `Module` and `Slot`): io-oauth + io-pim, io-imap, io-smtp + io-managesieve, io-maildir + io-mbox, io-jmap + io-msgraph + io-gmail, pimalaya-config.
- io-net-std reviewed by a fresh agent (nothing serious: code moved word for word, test and assert counts equal per file, the close path without the host's removal safe since handles are never minted again). Fixed: the spec's "No provider" scenario had no test (tests/no_provider.rs now, under no TLS feature); the public provider configurations documented as tying the crate's majors to rustls and native-tls (as `TlsError` already did), and `client_config`/`server_config` installing the process's default provider. Committed (init + content). Its Cargo.lock is to be committed at wave 7, relocked on the git pins: io-free-hosts tracked its own, and the rustls 0.23.46 hold lives only there.
- Pre-existing, for later changes: `client_config` builds on the process's provider (`ClientConfig::builder`) where `server_config` honours `Rustls::crypto` (`builder_with_provider`); `TlsError` not `#[non_exhaustive]` while its variants follow features; the TLS integration tests run only under `rustls-ring`.
- pimalaya-config ported (78 tests all-features, every set equal to before); no TLS provider pulled, as before (the old lock listed native-tls through a weak feature, never built).
- pimalaya-config 64264c3, io-oauth c1fc1ac, io-pim a626b39 committed after fresh reviews (nothing serious; test and assert counts equal per file, no feature set gaining or losing a crate beyond config's plain io-env/io-fs/io-process/io-notify, the same code the old io-free carried; fixed: config's redundant BREAKING entry on unreleased API dropped and its log precise on io-net-std building its socket host; io-oauth's stale "io-free's TimeNow" line; io-pim's log on which file asks). Cargo.lock left out of each; io-pim's .cargo/ is untracked and not gitignored there.
- io-maildir 0f03923 and io-mbox c0ab09c committed after a fresh review (nothing serious; `mbox_locks_group!` checked from a throwaway crate renaming io-free; fixed three doc lines). io-http b2b2a21: its deny.toml allows io-net's git source (found by the jmap agent; every other family deny.toml allows the whole org).
- Pre-existing, for later changes: io-imap's tests/auth.rs does not build under `--no-default-features --features client` (its SCRAM module not gated on `scram`); io-msgraph's src/lib.rs doctest fails without `client`.
- io-imap committed after a fresh review (nothing serious; the old `App::close` and `app.run(|io| io.close(h))` checked equal, including the failed close; no host dropping the manual removal closes a stream on its own; stale paths in earlier Unreleased CHANGELOG entries updated).
- io-jmap, io-msgraph, io-gmail committed after a fresh review (nothing serious; every test host's closes go through a pump, so the dropped manual removals are safe).
- Harness at wave 5 (io-free e8e9ac2, io-net, io-smtp's port; ext4, core 12, perf through `nix-shell -p perf`), interleaved with the wave 0 binaries, instructions per iteration:

| Case | base-1 | base-2 | new-3 | new-4 |
| --- | --- | --- | --- | --- |
| peek | 285 | 285 | 271 | 270 |
| until | 483 | 483 | 469 | 469 |
| read | 465 | 465 | 449 | 449 |
| write | 610 | 611 | 607 | 606 |
| io-smtp NOOP | 1897 | 1898 | 1882 | 1881 |

  Every case at or under the baseline, the A/A spread 1.
- io-smtp and io-managesieve committed after a fresh review (nothing serious; the four dropped manual removals were all in close arms, now the pump's; stale paths of earlier Unreleased CHANGELOG entries and two open io-managesieve deltas updated). The review caught io-imap's commit carrying its untracked-before .cargo/config.toml (io-imap does not gitignore .cargo/, my `git add -A` took it): amended out, io-imap now 2d0c54a. io-smtp does not gitignore .cargo/ either: left out by hand. Every other commit of the wave checked: no .cargo, no Cargo.lock.
- Wave 5 done.
- Wave 6: Himalaya fc2468d6 (`coroutine-v2`). Tests equal to the reference tree (939 + 25 ignored default and all features, 342 maildir-only), clippy clean on the CI matrix, 66 `--json` commands over a loopback dovecot (target/himalaya-bed, fictional corpus, reset per run) and a local Maildir identical to the reference binary once Maildir names, UIDVALIDITY and the binary name in a usage error are masked (two reference runs differ in those same values). Fresh review: nothing serious; fixed the spec's stale tag-module mention, the CHANGELOG's "io-free's words" (now io-fs's), io-env moved to dev-dependencies.
- Landed: log written, status landed, change archived. Left for the owner (wave 7): push in dependency order, create the GitHub repositories of the new crates (io-net, io-env, io-random, the six std hosts), relock each repository on the pushed revisions and commit the locks (io-net-std's keeps rustls 0.23.46 or migrates), CI green, tags.
