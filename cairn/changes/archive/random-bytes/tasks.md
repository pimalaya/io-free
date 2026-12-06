---
cairn: tasks
change: random-bytes
---

# Tasks

- [x] Tests first (tests/random.rs), failing on the missing module: the bytes asked reach the coroutine through a vocabulary bound by `RandomIo`, a host without a source says so, a failed source keeps the host's error whole, the request forwards through a layer
- [x] Test of a reply of another length, seen failing against `Io::random_bytes` handing the reply as is
- [x] src/random.rs: `RandomBytes`, `RandomError`, `RandomIo`
- [x] src/io.rs: `Io::random_bytes`, raising `RandomError::Length`
- [x] src/forward.rs: `Forward` for `RandomBytes`
- [x] Docs: the src/lib.rs header, the filesystem module's "What is not here"
- [x] fmt, clippy on all targets with warnings denied, the whole suite
- [x] Fold into cairn/spec/requests.md, log, archive; CHANGELOG
- [ ] pimalaya-stream: a host answering `RandomBytes` (not part of this change)
- [ ] io-imap, io-smtp: the SCRAM nonce asked through `Io::random_bytes` (not part of this change)
