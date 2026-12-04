---
cairn: tasks
change: buffer-shrink
---

# Tasks

- [x] Regression tests, failing first: a consumed large reply, the bytes left after one, a removed stream
- [x] Guard test: a large reply still being read keeps its memory
- [x] `ReadBuffer` remembers its capacity and shrinks back to it in `consume` and `remove`
- [x] Hysteresis: shrink only once the unread bytes fit in half the capacity; a test of a buffer kept grown near its capacity, failing on the version without it
- [x] Core, io-smtp and IMAP port suites, clippy
- [x] Fold into spec, log, archive; CHANGELOG
