---
cairn: log
change: write-chunks
landed: 2026-12-04
---

# Write chunks allocated once

The night audit found that `Io::write` sized only its first chunk: when a write had several pieces, each later chunk grew by amortized doubling, 105 reallocations in all across the chunks of a 1 MiB write in 1000 pieces, with a capacity reaching 126144 bytes for a chunk of 65536. `Io::write` now reserves each chunk at its final size once the previous one was answered, so a chunk is allocated once and only one is live at a time. Measured with `perf stat -e instructions:u` on a 1 MiB write: 163257 instructions in 1000 pieces before, 138529 after (-15%); 62932 to 61562 in 7 pieces; one piece unchanged (61117 to 61037).

`Io::write_owned` is added: a buffer of at most `WRITE_CHUNK` bytes reaches the host as is, saving the copy `Io::write` makes for commands built in a `Vec`.

tests/allocations.rs guards both with a per-thread counting allocator. The core, io-smtp and IMAP port suites stay green.

Capabilities moved: driver (requests own their data, replies borrow).
