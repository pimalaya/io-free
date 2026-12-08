---
cairn: tasks
change: named-request-params
---

# Tasks

- [x] Baseline: 148 tests pass, 4 ignored (`--all-features`)
- [x] `NetReadParams`, `NetWriteParams`, `NetTlsUpgradeParams`, `NetTlsAcceptParams`, `NetSendToParams`, `NetBindData` replace the tuples
- [x] README, examples/hello.rs and the test hosts read `params.<field>`
- [x] Layout guard (check-rust-layout.sh) passes
- [x] Tests, clippy, `--no-default-features`, docs, fmt, cairn verify, Miri in both aliasing models
- [x] Fold into cairn/spec/requests.md, log, archive; CHANGELOG
