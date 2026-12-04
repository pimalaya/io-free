---
cairn: log
change: allocation-guards
landed: 2026-12-04
---

# Allocation guards

tests/allocations.rs counts allocations, reallocations and peak live bytes per thread with a global allocator of its own, no dependency added. It holds three guards: no request but a write allocates, over both host buffers; a forwarding layer allocates nothing of its own; a buffer flooded to its limit holds no more than its limit. An allocation added to every `Pump::resume` left the rest of the suite green and fails the first two.

The third failed on the tree: `ReadBuffer::spare` grew with `Vec::resize`, whose amortized doubling held 8192 bytes for a limit of 5000, and 134218276 peak heap bytes for a 100 MiB limit from 4096 bytes. It now reserves the doubled length exactly: 104858148 bytes for the same flood, at 7.81 M instructions against 7.76 M (`perf stat -e instructions:u`, three runs each, release). io-smtp and the IMAP port use limits their capacity reaches by doubling and did not change.

CONTRIBUTING.md states the allocation rule for the core and for every protocol crate on it.

Capabilities moved: buffers (capacity never above the limit), driver (no request but a write allocates).
