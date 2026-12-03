---
cairn: tasks
change: view-advance
---

# Tasks

- [x] Regression test, failing first: consuming advances the view
- [x] `ReadView::consume` moves `data` past the consumed bytes
- [x] Reorder the two core tests that read `data` after consuming
- [x] IMAP port: drop the offsets of the exchange and the IDLE wait; io-smtp unchanged
- [ ] Miri on the whole suite, with the evening run
- [x] Fold into spec, log, archive; CHANGELOG
