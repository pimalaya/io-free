---
cairn: tasks
change: layer-buffer-lent
---

# Tasks

- [x] Reproduce: two layers in turn over owned buffers, two lines in one read, the second layer reads again below and gets EOF
- [x] Guard test: two layers in turn over a lent buffer complete on one read
- [x] Lend the buffer in the core's `relay!` test layer and soundness relay, and in io-smtp's soundness relay
- [x] Document the rule in src/lib.rs (Layers), `Pump::new` and the forwarded read
- [x] Fold into spec, log, archive; CHANGELOG
