---
cairn: tasks
change: peek-or-read
---

# Tasks

- [x] Regression test, failing first: `read_until` on an empty buffer polls the coroutine once per request (3 polls before, 2 after)
- [x] `PeekOrRead` future and `PeekingOr` state in the driver, the read built by a function so the state does not grow
- [x] The pump lends when bytes are unread or the stream ended, else hands the read to the host
- [x] `Io::read_until` peeks or reads in one request
- [x] Misuse tests: a reply of another kind panics; a driver may lend an empty view instead of reading
- [x] Miri on tests/soundness.rs, both aliasing models, on the verifier's tree; the merged tree waits for the evening Miri run
- [x] io-smtp and IMAP port suites unchanged and passing
- [x] Instruction counts before and after (bench of the night audit's speed angle)
- [x] Fold into spec, log, archive; CHANGELOG
