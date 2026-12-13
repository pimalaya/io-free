---
cairn: log
change: the-core-knows-no-request
landed: 2026-12-13
---

# The core knows no request

io-free defines no request any more. The network, filesystem, time, environment, program, random and notification requests left for crates of their own, one per domain (io-net, io-fs, io-time, io-env, io-process, io-random, io-notify), each host a crate per domain and runtime (io-net-std, ...), as the owner ruled on 2026-12-13. What stays is the machinery: vocabularies and groups, the driver, the pump, the buffers, layers, the catalogue.

A request crate plugs in through hooks that name no domain:

- `Fallible`, a reply built from the request's error, which `Answer::fail` takes;
- `Lend`, a read answered by lending a stream's bytes, which `Answer::lend` records and `PeekOrRead` falls back on;
- `Refused`, why the pump refuses a request unseen by the host (out of step, or past `RUN_STREAMS`), which `Request::refuse` turns into the request's own failure;
- `Answer::viewed` with `Viewed`, `HostBuffers::drain` and `forward::copy`, public now.

`Handle` and `ReadView` moved to `buffer`, `Io::peek` to `io`; `slot` keeps `Route` alone; a group macro gets the core's path (`(@embed $io, ...)`). `App::close` is gone: the pump forgets a closed stream's buffer and mark as it hands the close out, at every level of layers, so a forwarded close does nothing of its own. A CI job refuses a request, a slot or a reply hook implemented in src/.

Measured on the harness of the-driver-knows-no-stream (instructions per iteration, ext4, one core, two copies of each build): the first build cost 6 to 9 instructions on peeks and reads, the pump's buffer removal making `ReadBuffer::shrink` a second caller that LLVM then kept out of line on every consume. With the shrink's check inline and its body cold, peek went from 285 to 271, read-until from 483 to 468, read from 465 to 447, write from 611 to 607. The io-smtp NOOP case, measured once io-smtp moved, went from 1897 to 1882; every case at or under the baseline, the spread between two copies 1.

requests.md is gone, its requirements in the domain crates' specs. Capabilities moved: vocabulary (the core names no request, groups, slots, layers, the catalogue), buffers (a run dropped mid-command, the pump's own answers, peeks), driver (the driver and the pump allocate nothing).

The consumers moved in the same wave, each reviewed by a fresh agent and committed on its branch, none pushed: io-net (new), io-fs, io-time, io-process and io-notify (rewritten on master), io-env and io-random (new); io-net-std, io-fs-std, io-time-std, io-env-std, io-process-std and io-random-std (new, from io-free-hosts); io-socks, io-http, io-oauth, io-pim, io-imap, io-smtp, io-managesieve, io-maildir, io-mbox, io-jmap, io-msgraph, io-gmail, pimalaya-config and Himalaya. Every suite keeps its counts; Himalaya's `--json` outputs over 66 commands match the previous binary once the values generated per run are masked. The Cargo.lock files stay out of the commits until a relock on the pushed revisions; the journal beside the archived change lists every commit, the reviews' fixes and the follow-ups left (async hosts, the notify hosts, rustls 0.23.49, pre-existing defects found on the way).
