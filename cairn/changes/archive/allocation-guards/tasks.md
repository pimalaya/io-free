---
cairn: tasks
change: allocation-guards
---

# Tasks

- [x] tests/allocations.rs: a per-thread counting allocator, no dependency
- [x] Guard: no request but a write allocates (now, sleep, peek, read, read with timeout, read until), over a `ReadBuffer` and `ReadBuffers`
- [x] Guard: a forwarding layer allocates nothing of its own, a write's chunk going down as it is
- [x] Guard shown to catch a regression: an allocation added to `Pump::resume` fails both, the rest of the suite stays green
- [x] Regression test, failing first: a buffer flooded to its limit held 8192 bytes for a limit of 5000
- [x] `ReadBuffer::spare` reserves exactly the doubled length
- [x] Core, io-smtp and IMAP port suites green, clippy clean
- [x] CONTRIBUTING.md: the allocation rule for the core and its protocol crates
- [x] Fold into spec, log, archive; CHANGELOG
