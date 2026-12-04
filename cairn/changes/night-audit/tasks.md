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
- [x] 1 Core soundness
- [x] 2 io-smtp security, STARTTLS buffered plaintext first
- [ ] 3 Core generated situations: seeded test and fuzz target (cut short by the machine cutting out at 21:52 on 2026-12-03, deferred to the night of 2026-12-04)
- [ ] 4 io-smtp differential against master, fault table, existing fuzz targets (deferred likewise)
- [x] 5 Nesting
- [x] 6 Speed
- [x] 7 Allocations and size
- [x] 8 Coverage of both crates
- [x] 9 io- family: migration confidence per crate
- [x] 10 Apps: confidence for himalaya, neverest, Android

## Judge and apply

- [ ] Each finding replayed by a verifier, kept only with a failing test
- [ ] Each kept finding read by two judges, for and against
- [ ] Agreed findings applied one at a time: soundness and data, one-way, patchable; each with its test, cairn change, log and commit
- [ ] Split or unreproduced findings in the report with both arguments
- [x] Rename the crate to io-free (owner ruling 2026-12-04), after the last group and before any publication: package, directory (~/code/pimalaya/io-free), repository URL, dependents (io-smtp, the IMAP port), docs and active cairn; landed logs and archived changes keep the old name as history

## Gates

- [ ] Miri green in both models on the final tree
- [ ] Coverage full or every uncovered line justified
- [ ] Each fuzz target run for its set time with no crash
- [ ] clippy, docs, fmt; io-smtp and the IMAP port green; cairn conformant
- [ ] report.md, with the family and app confidence
- [ ] A shared MSRV job in pimalaya/nix building each crate with the toolchain its rust-version names (owner, 2026-12-04, later); io-free is at 1.85, checked so far only with clippy's incompatible_msrv
