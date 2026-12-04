---
cairn: tasks
change: write-chunks
---

# Tasks

- [x] `Io::write` reserves each chunk at its final size once the previous one was answered
- [x] `Io::write_owned`, handing a buffer of at most `WRITE_CHUNK` bytes over as is
- [x] tests/allocations.rs: a counting allocator asserting one allocation per chunk, no reallocation, exact capacities and a peak of one chunk, over 1 to 1000 pieces; the owned write handing its buffer over
- [x] Core, io-smtp and IMAP port suites green, clippy clean
- [x] Fold into spec/driver.md, log, archive
