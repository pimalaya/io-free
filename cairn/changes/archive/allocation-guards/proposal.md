---
cairn: change
id: allocation-guards
status: landed
created: 2026-12-04
---

# Allocation guards

The core claims it allocates nothing per request but a write's chunks, and that a read buffer grows up to the limit its host sets. No test held either claim: an allocation added to every resume of the pump left the whole suite green (57 tests). The night audit of 2026-12-03 measured both with a counting allocator in a scratch harness only.

Running that check on `ReadBuffer` found the second claim broken. `spare` grew the buffer with `Vec::resize`, which reserves through amortized doubling: from 4096 bytes towards a limit of 5000 the buffer held 8192 bytes, and from 4096 bytes towards 100 MiB (a phone's IMAP literal limit) it held 128 MiB. A buffer holds up to twice its limit whenever the limit is not its capacity times a power of two; a peer reaches it by sending without being consumed.

`spare` now reserves exactly the doubled length, so a buffer's capacity never exceeds its limit. The guarantee is on capacity, not on the heap at every instant: while a reallocation copies, the old and new blocks briefly coexist. Growth stays a doubling, so its cost per byte does not change.

tests/allocations.rs lands the guards, with a global allocator counting per thread and no new dependency: no request but a write allocates, directly and through a forwarding layer; a write allocates once per write; a buffer flooded to its limit holds no more than its limit, for `ReadBuffer` and `ReadBuffers`. CONTRIBUTING.md states the rule for every protocol crate on the core.

Consumers: none moves. io-smtp (16 KiB to 128 KiB) and the IMAP port (4 KiB or 64 KiB to 1 MiB) use limits their capacity reaches by doubling, so their buffers were already exact; a host with any other limit now holds less.
