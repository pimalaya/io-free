---
cairn: tasks
change: layer-pinned
---

# Tasks

- [x] Guard test, failing first: two layers over a coroutine holding 4 KiB each stay under 1 KiB (8928 bytes for one by-value layer, rerun on the merged tree; 344 for each pinned one before the buffer was lent)
- [x] Layers section of src/lib.rs: the pinned shape over a lent buffer, why, and the owned-future case
- [x] Soundness relay and the `relay!` of the macro tests take their coroutine pinned, keeping their lent buffer
- [x] tests/nesting.rs (`relay_any`, `relay`) and tests/groups.rs (`frozen`) take their coroutine pinned, every level pinned before nesting
- [x] io-smtp: soundness relay, tests/nesting.rs `relay` and `xor`, and `http_over_net` example pinned
- [x] Fold into spec, log, archive; CHANGELOG
