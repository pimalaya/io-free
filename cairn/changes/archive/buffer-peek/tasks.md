---
cairn: tasks
change: buffer-peek
---

# Tasks

- [x] `Peek` future and `Peeking` state in the driver, `Driver::lend` answering it
- [x] The pump answers peeks from its buffers, unseen by the host
- [x] `Io::peek`; `Io::read_until` peeks first
- [x] Tests: peek without host request, read_until on buffered bytes, misuse panics, a layer answering its inner peeks
- [x] IMAP port: IDLE wait peeks first, protocol workaround removed, regression test still passing
- [ ] Miri on the whole suite, with the evening run
- [x] Fold into spec, log, archive; CHANGELOG
