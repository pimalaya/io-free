---
cairn: tasks
change: the-driver-knows-no-stream
---

# Tasks

- [x] Analysis in proposal.md: where a peek travels (the request sum rejected, `Ask` beside it), what moves, the unsafe surface, risks
- [x] Prototype on a copy of the tree (target/bench/proto-io-free), kept as prototype.diff
- [x] Harness (bench/), A/A check, measures before and after: peek, `read_until` of one byte on an empty buffer, read, write, io-smtp NOOP
- [x] Second form answering peeks and wakes in place, measured
- [x] Gate: failed, `Io::peek` +9.7 %; the current design stays, nothing of src/ changed
- [ ] Owner: keep the gate, or weigh the peek against the reply loops (proposal.md, Decision)
- [ ] If landed: soundness tests rewritten for the three-state slot, Miri in both models, fold, log, archive, CHANGELOG
