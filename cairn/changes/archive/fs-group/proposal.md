---
cairn: change
id: fs-group
status: landed
created: 2026-12-05
---

# A filesystem group

## Why

Wave 0 of cairn/changes/family-migration (P2): io-maildir, io-vdir and io-mbox each spell their own filesystem yields (`MaildirYield`, 15 variants batched over path sets; `VdirYield`, 12 batched plus randomness; `MboxYield`, 19 on single paths with offsets, locks, a temporary file, the clock and a sleep), and each ships its own std driver answering them. The owner ruled on 2026-12-05 for one group in io-free, one request per path, answered by an `FsHost` in pimalaya-stream; locks (dotlock, fcntl) stay io-mbox's own requests; the clock, randomness and identity are parameters.

## What

A `fs` module beside `net`, on its model:

- Fifteen requests, one path each: `FsFileRead`, `FsFileWrite` (a `FsFileWriteMode`: `Create`, `CreateNew`, `Truncate`; and `private`, mode 0600 on creation), `FsFileReadRange`, `FsFileWriteRange`, `FsFileTruncate`, `FsFileRemove`, `FsFileCopy`, `FsFileSync`, `FsDirRead`, `FsDirCreate` (with parents), `FsDirRemove` (empty or recursive), `FsDirSync`, `FsPathRename`, `FsPathMeta` (`FsMeta`: kind, length, modification time since the epoch, inode), `FsPathCanonicalize`.
- `FsError` (`NotFound`, `AlreadyExists`, `PermissionDenied`, `Interrupted`, `Failed` keeping the host's error whole) on the model of `NetError`, and `FsFallible`, written by a private `fs_fallible!` as `net_fallible!` does.
- The `Fs` vocabulary (`FsYield`, `FsOutput`), the `fs_group!` macro for an entry `Fs(group io_free::fs_group)`, the `FsIo` capability, a `Forward` impl per request (every reply owns its data, so `forward::owned`), and one `Io` method per request.
- A path is a `/`-separated `String`, not bytes: coroutines compose names as text, the same path reaches any host (Unix bytes, Windows UTF-16, a remote or in-memory filesystem), and the three crates already carry string paths. A non-UTF-8 name read from a directory comes lossy (U+FFFD), as the three std drivers do today, so a request naming it fails `NotFound` rather than passing unseen.
- A missing path is `FsError::NotFound`, never an empty reply: the three crates today read a missing directory as empty and a missing file as `false`, each in its driver; the coroutine now decides.

`FsMeta::modified` is a `Duration` since the Unix epoch (`None` before it or where the platform has none), which the three crates' `(mtime_secs, mtime_nanos)` pairs map to; the inode stays, both vdir and mbox use it to tell an unchanged file from a rewritten one.

## Mapping of today's yields

| Crate | Variant today | Becomes |
|---|---|---|
| io-maildir | `WantsFileExists(set)` | one `FsPathMeta` per path, `kind == File`; `NotFound` is `false` |
| io-maildir | `WantsDirExists(set)` | one `FsPathMeta` per path, `kind == Dir` |
| io-maildir | `WantsDirRead(set)` | one `FsDirRead` per directory; `NotFound` lists empty; `MaildirFileKind` from `kind` and `link` (a link to `Missing` is `Other`) |
| io-maildir | `WantsFileRead(set)` | one `FsFileRead` per file |
| io-maildir | `WantsFileCreate(map)` | one `FsFileWrite` (`Create`) per file, after an `FsDirCreate` of a parent the coroutine cannot know exists |
| io-maildir | `WantsDirCreate(set)` | one `FsDirCreate` per directory |
| io-maildir | `WantsDirRemove(set)` | one `FsDirRemove { recursive: true }` per directory |
| io-maildir | `WantsRename(pairs)` | one `FsPathRename` per pair |
| io-maildir | `WantsCopy(pairs)` | one `FsFileCopy` per pair |
| io-maildir | `WantsFileSync(set)` | one `FsFileSync` per file; the client's `skip_sync` becomes a coroutine parameter |
| io-maildir | `WantsDirSync(set)` | one `FsDirSync` per directory; same parameter |
| io-maildir | `WantsTime` | a parameter (the wall clock given before the call) |
| io-maildir | `WantsPid` | a parameter |
| io-maildir | `WantsCounter` | a parameter |
| io-maildir | `WantsHostname` | a parameter |
| io-vdir | `WantsRandom { len }` | a parameter (random bytes given before the call) |
| io-vdir | `WantsFileExists(set)` | one `FsPathMeta` per path |
| io-vdir | `WantsDirExists(set)` | one `FsPathMeta` per path |
| io-vdir | `WantsDirRead(set)` | one `FsDirRead` per directory, `NotFound` lists empty, names joined by the coroutine |
| io-vdir | `WantsFileMeta(set)` | one `FsPathMeta` per path, a non-file left out by the coroutine |
| io-vdir | `WantsFileRead(set)` | one `FsFileRead` per file; the tolerant read keeps the error per file |
| io-vdir | `WantsFileCreate(map)` | one `FsFileWrite` (`Create`) per file, after an `FsDirCreate` of a parent the coroutine cannot know exists |
| io-vdir | `WantsDirCreate(set)` | one `FsDirCreate` per directory |
| io-vdir | `WantsDirRemove(set)` | one `FsDirRemove { recursive: true }` per directory |
| io-vdir | `WantsFileRemove(set)` | one `FsFileRemove` per file, `NotFound` taken as done by the coroutine |
| io-vdir | `WantsRename(pairs)` | one `FsPathRename` per pair |
| io-vdir | `WantsCopy(pairs)` | one `FsFileCopy` per pair |
| io-mbox | `WantsDirRead(path)` | `FsDirRead`, `NotFound` lists empty; `DirLink` is `kind == Dir` with `link` |
| io-mbox | `WantsDirCanonical(path)` | `FsPathCanonicalize`, an error being `None` |
| io-mbox | `WantsDirCreate(path)` | `FsDirCreate` |
| io-mbox | `WantsFileMeta(path)` | `FsPathMeta`, `NotFound` being `None` |
| io-mbox | `WantsFileRead { path, offset, len }` | `FsFileReadRange` |
| io-mbox | `WantsFileWrite { path, offset, bytes }` | `FsFileWriteRange` (a failed append still restores the length) |
| io-mbox | `WantsFileTruncate { path, len }` | `FsFileTruncate` |
| io-mbox | `WantsFileSync(path)` | `FsFileSync` |
| io-mbox | `WantsFileCreate(path)` | `FsFileWrite` (`CreateNew`, empty), `AlreadyExists` being `false` |
| io-mbox | `WantsFileRemove(path)` | `FsFileRemove`, `NotFound` taken as done |
| io-mbox | `WantsRename { from, to }` | `FsPathRename` |
| io-mbox | `WantsTempFile { path, offset }` | `FsFileWrite` (`CreateNew`, `private`, empty) at a name the coroutine composes from parameters (pid, counter, time), beside the mbox, then the fallback directory (a parameter) on `PermissionDenied`; the run's bookkeeping of which temporary file holds the only intact tail moves into the coroutine's output |
| io-mbox | `WantsDotlockCreate(path)` | stays the crate's own (lock) |
| io-mbox | `WantsDotlockRefresh(path)` | stays the crate's own (lock) |
| io-mbox | `WantsDotlockRemove(path)` | stays the crate's own (lock) |
| io-mbox | `WantsFcntlLock(path)` | stays the crate's own (lock) |
| io-mbox | `WantsFcntlUnlock(path)` | stays the crate's own (lock) |
| io-mbox | `WantsTime` | a parameter for the wall clock (the stale dotlock age), plus io-free's `TimeNow` for elapsed time within a run |
| io-mbox | `WantsSleep(millis)` | io-free's `TimeSleep` |

A batch of N paths becomes N requests: one resume each, no extra I/O. A coroutine wanting them answered in parallel runs them under a layer of its own; the owner ruled out batches.

## Consumers

io-maildir, io-vdir and io-mbox in wave 3 of the family migration; pimalaya-stream answers the group with `FsHost` (its change `fs-and-time-hosts`). No existing consumer of io-free moves: the group is new, nothing else changes.

## Risks

- Classic POSIX fcntl locks (every Unix but Linux and Android, where io-mbox takes open file description locks) are released when the process closes any descriptor of the file: a host answering a ranged read by opening and closing the file would drop io-mbox's lock. `FsHost` in pimalaya-stream holds a file open for the lock answer and routes every request on that path through it; another host must do the same.
- The sums of a vocabulary embedding the group: `FsYield` is 64 bytes on 64-bit targets, as large as `NetYield`, and `FsOutput` 48: a vocabulary embedding it beside the network group keeps the request sum the network group already gives it.
