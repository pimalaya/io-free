---
cairn: log
change: wave0-review
landed: 2026-12-06
---

# Wave 0 review: what the filesystem and zero-timeout docs promise

A fresh review of wave 0 (cairn/changes/family-migration) tested the docs of the filesystem group and of a zero read timeout against pimalaya-stream's `FsHost` and `NetHost`, and found three promises wrong or missing. A request naming a directory entry whose name is not valid UTF-8 does not fail with `NotFound`, as the `fs` module docs said: the lossy name reaches the file which has it, if any. A copy onto the file itself was unspecified, std's copy emptying the target first and so losing the source: it is now refused with `Failed`, the file left whole. A zero read timeout looks at the stream only, never at the bytes an earlier read left in the pump's buffer: a coroutine asking whether any byte is there peeks first, as io-http's reuse probe does. The review also confirmed that a file standing where a directory is expected (`ENOTDIR`) counts as a missing parent, which io-maildir relies on; the spec now says so in words. The `NetError::TimedOut` docs now cover any deadline a host holds (a read's, and pimalaya-stream's connect, TLS upgrade and write deadlines).

Docs only, no code: the `fs` module, `FsError::NotFound`, `FsFileCopy`, `NetRead`, `Io::read_timeout` and `NetError::TimedOut`, and CHANGELOG. pimalaya-stream's `FsHost` refuses a copy onto itself and answers `ENOTDIR` as `NotFound` (its change fs-and-time-hosts); another host answering `FsFileCopy` should refuse a copy onto itself too.

Capabilities moved: requests ("A zero read timeout reads only what is there", "Filesystem requests name one path each", "Filesystem requests fail without ending the coroutine" and "A file is written whole or at a range" modified, each keeping its scenarios and gaining one: "Unread bytes and a zero timeout", "A file as a parent", "A file copied onto itself").

Verified: the change's tasks.md lists the docs, the delta and the CHANGELOG as done; no code changed, so no test run belongs to it. The behaviours the docs now promise are held by pimalaya-stream's hosts, tested in its change fs-and-time-hosts.
