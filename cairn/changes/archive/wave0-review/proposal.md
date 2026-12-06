---
cairn: change
id: wave0-review
status: landed
created: 2026-12-06
---

# Wave 0 review: what the filesystem and zero-timeout docs promise

## Why

A fresh review of wave 0 (cairn/changes/family-migration) tested what the docs of the filesystem group and of a zero read timeout promise against pimalaya-stream's `FsHost` and `NetHost`, and found three promises wrong or missing:

- The module docs said a request naming a directory entry whose name is not valid UTF-8 fails with `NotFound`. It does not: the lossy name may be another file's name (`a\xff` listed as `a\u{fffd}`, beside a real `a\u{fffd}`), and the request reaches that file.
- Nothing said what a copy onto the file itself does. std's copy opens the target emptied first, so the source is lost.
- A zero read timeout "reads only what is already there", but the host never sees the bytes an earlier read left unread in the pump's buffer: with nothing new on the stream it answers `TimedOut` while bytes wait in the buffer. io-http's reuse probe peeks first; the docs did not say a coroutine must.

The review also confirmed that a file standing where a directory is expected (`ENOTDIR`) is a missing parent, which io-maildir relies on: the spec's "missing path or parent" now says so in words.

## What

- Docs only, no code: the module docs of `fs` (lossy names), `FsError::NotFound` (a file where a directory is expected), `FsFileCopy` (a copy onto itself refused with `Failed`, the file left whole), `NetRead` and `Io::read_timeout` (a zero timeout looks at the stream only; peek first).
- Spec: the four requirements below, modified.

## Consumers

pimalaya-stream's `FsHost` refuses a copy onto itself and answers `ENOTDIR` as `NotFound` (its change fs-and-time-hosts); io-http already peeks before its zero-timeout probe. Another host answering `FsFileCopy` should refuse a copy onto itself too.
