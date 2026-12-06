---
cairn: tasks
change: run-guard
---

# Tasks

- [x] Tests first (tests/run.rs), failing on the missing module: an async host dropping the future of a run mid-command refuses its next command, the late reply left on the wire and nothing written; a run that completes leaves the stream in step
- [x] src/run.rs: `RunGuard`, `RunDropped`, a doc example that runs
- [x] The src/lib.rs header names it
- [x] fmt, clippy on all targets with warnings denied, the whole suite
- [x] Fold into cairn/spec/buffers.md, log, archive; CHANGELOG
- [ ] Protocol crates: one sentence in each `XClientAsync::run` documentation, and the guard in their Tokio examples (not part of this change)
