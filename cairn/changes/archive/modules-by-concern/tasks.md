---
cairn: tasks
change: modules-by-concern
---

# Tasks

- [x] Baseline: 147 tests pass, 4 ignored (`--all-features`)
- [x] src/io.rs keeps the token; each group's `Io` methods move beside its requests
- [x] src/net.rs split: net/connect.rs, net/tls.rs, net/wait.rs, net/datagram.rs; src/datagram.rs removed
- [x] src/fs.rs split: fs/file.rs, fs/dir.rs, fs/path.rs
- [x] `net_group!`, `fs_group!`, `datagram_group!` emit the new paths; tests and docs follow
- [x] Docs cut to inline-001, inline-002 and header-004; README rewritten with a compiled example
- [x] Layout guard (check-rust-layout.sh) passes
- [x] Tests, clippy, `--no-default-features`, docs, fmt, cairn verify, Miri in both aliasing models
- [x] Fold into cairn/spec/requests.md, log, archive; CHANGELOG
