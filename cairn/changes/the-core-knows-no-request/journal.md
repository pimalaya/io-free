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
- io-socks ee9f71d (master) and io-http 8a16606 (`coroutine-v2`) committed, reviewed by a fresh agent (no code defect; stale spec and CHANGELOG wording fixed). Their Cargo.lock files (and io-http's fuzz/Cargo.lock) stay uncommitted: they record the local path patches, relocked on the pushed revisions at wave 7.
