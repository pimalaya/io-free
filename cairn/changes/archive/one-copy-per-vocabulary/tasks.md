---
cairn: tasks
change: one-copy-per-vocabulary
---

# Tasks

- [x] Measure a minimal SMTP sender over one vocabulary, two, and one inside a forwarding layer (cargo llvm-lines, stripped release size)
- [x] State the cost and the rule in the crate docs (src/lib.rs, Requests and vocabularies)
- [x] `Io::write` asks every chunk through one private `write_chunk`, one `Ask` type per vocabulary
- [x] `Io::write_owned` asks its single chunk through `write_chunk` too
- [x] io-smtp: the rule in its coroutine module, with the layer as a compiled doc example
- [x] Fold into spec, log, archive
- [ ] A CI guard recording an IR or size budget for a two-vocabulary example (needs cargo-llvm-lines in the devshell; owner's call)
