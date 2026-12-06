---
cairn: tasks
change: fs-replaced
---

# Tasks

- [x] Test first, failing on the missing variant: a host answering `FsError::Replaced` reaches the coroutine as such, through a layer too, with its message and no source
- [x] `FsError::Replaced` in src/fs.rs, its `Display`, the module's Failures section
- [x] `#[non_exhaustive]` on `FsError` and `NetError`
- [x] fmt, clippy on all targets with warnings denied, the whole suite
- [x] Fold into cairn/spec/requests.md, log, archive; CHANGELOG
- [ ] pimalaya-stream: `fs_held_stale` answers `FsError::Replaced` (not part of this change)
- [ ] io-mbox: `replaced` matches `FsError::Replaced`, without std (not part of this change)
