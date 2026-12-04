---
cairn: tasks
change: slot-header
---

# Tasks

- [x] Regression test, failing first under Miri: a request of a vocabulary aligned wider than the pump's
- [x] `Header` holds the vocabulary and the owner; `slot_of` reads it before casting to `Slot<V>`
- [x] Guard: another thread reads the header while the driver's context writes the slot
- [x] Miri with the symbolic alignment check, in CI and CONTRIBUTING.md
- [x] Core, io-smtp and IMAP port suites; Miri on the soundness suite in both models
- [x] Fold into spec, log, archive; CHANGELOG
