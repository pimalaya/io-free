---
cairn: tasks
change: fs-group
---

# Tasks

- [x] src/fs.rs: the fifteen requests, their params, `FsError`, `FsFallible` (`fs_fallible!`), `FsKind`, `FsDirEntry`, `FsMeta`, `FsFileWriteMode`, the `Fs` vocabulary, `fs_group!`, `FsIo`, one `Io` method per request
- [x] src/forward.rs: a `Forward` impl per request, through `forward::owned`
- [x] src/lib.rs header and the `vocab!` docs name the group
- [x] tests/fs.rs: every request and its reply through a vocabulary bound by `FsIo`, a failure keeping the host's error whole, the error messages, the group forwarded from a vocabulary embedding it
- [x] CHANGELOG
- [x] pimalaya-stream `FsHost` answering every request with std::fs (its change `fs-and-time-hosts`)
- [ ] Owner review of the path type (`String`) and of `FsError` keeping no path
- [x] Fold delta.md into cairn/spec/requests.md, log, archive (controller)
- [ ] io-maildir, io-vdir, io-mbox move onto the group (wave 3)
