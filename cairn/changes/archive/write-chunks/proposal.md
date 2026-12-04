---
cairn: change
id: write-chunks
status: landed
created: 2026-12-04
---

# Write chunks allocated once

The night audit of 2026-12-03 (allocation angle) found that `Io::write` sizes only its first chunk. Each full chunk leaves through `mem::take`, which leaves an empty `Vec`, and the next pieces grow it by amortized doubling. When a write has several pieces, every chunk after the first is reallocated on its way to `WRITE_CHUNK` bytes, and its capacity can overshoot: a 1 MiB write in 1000 pieces made 105 reallocations, and a chunk reached 126144 bytes of capacity for 65536 carried, so the bounded copy the spec promises held nearly twice `WRITE_CHUNK`. A single piece is not hit, one extend reserving the whole chunk.

`Io::write` now tracks the bytes left and, once a full chunk was answered, reserves exactly the next chunk's size: each chunk is allocated once, at its final size, and only one is live at a time. Reserving before the ask instead would hold two chunks at once, so it was set aside.

The same audit found that commands already built in a `Vec` are copied again by `Io::write`. `Io::write_owned` takes a `Vec<u8>` and hands it to the host as is when it fits one chunk, copying larger ones in chunks as `Io::write` does. It is additive.

Consumers: none moves; io-smtp and the IMAP port may switch their owned commands to `Io::write_owned`, a separate finding.
