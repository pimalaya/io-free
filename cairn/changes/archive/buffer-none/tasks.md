---
cairn: tasks
change: buffer-none
---

# Tasks

- [x] Tests first, failing on the missing type: a vocabulary of a clock and a program runs to completion over it, a peek through it sees an empty view of a stream that did not end, a read asked over it fails as `ReadBufferFull(0)`
- [x] Allocation test: a pump over it allocates nothing, failing with one allocation over `ReadBuffer::new(1, 1)`
- [x] `ReadBufferNone` in src/buffer.rs
- [x] Docs: the type, the src/lib.rs header
- [x] fmt, clippy on all targets with warnings denied, the whole suite
- [x] Fold into cairn/spec/buffers.md, log, archive; CHANGELOG
- [ ] Consumers: replace the dummy `ReadBuffer::new(1, 1)` sites once io-free is pushed and the pins re-locked (not part of this change)
