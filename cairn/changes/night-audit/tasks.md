---
cairn: tasks
change: night-audit
---

# Tasks

## Before

- [x] Owner rulings: commits unsigned and unpushed, fuzz/ folder, agent budget
- [x] Commit io-smtp `flat-io` baseline
- [x] Nightly toolchain with miri and rust-src, cargo-fuzz, tarpaulin, llvm-lines, llvm-cov through nix
- [ ] Baselines: test counts, coverage, binary and future sizes, free cores, /tmp space

## Attack

- [x] Miri: core suite, stacked and tree borrows (clean once the leak test told Miri its leak is on purpose)
- [ ] Miri: io-smtp library suite without TLS, tree borrows
- [ ] 1 Core soundness
- [ ] 2 io-smtp security, STARTTLS buffered plaintext first
- [ ] 3 Core generated situations: seeded test and fuzz target
- [ ] 4 io-smtp differential against master, fault table, existing fuzz targets
- [ ] 5 Nesting
- [ ] 6 Speed
- [ ] 7 Allocations and size
- [ ] 8 Coverage of both crates
- [ ] 9 io- family: migration confidence per crate
- [ ] 10 Apps: confidence for himalaya, neverest, Android

## Judge and apply

- [ ] Each finding replayed by a verifier, kept only with a failing test
- [ ] Each kept finding read by two judges, for and against
- [ ] Agreed findings applied one at a time: soundness and data, one-way, patchable; each with its test, cairn change, log and commit
- [ ] Split or unreproduced findings in the report with both arguments

## Gates

- [ ] Miri green in both models on the final tree
- [ ] Coverage full or every uncovered line justified
- [ ] Each fuzz target run for its set time with no crash
- [ ] clippy, docs, fmt; io-smtp and the IMAP port green; cairn conformant
- [ ] report.md, with the family and app confidence
