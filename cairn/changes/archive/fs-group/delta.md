---
cairn: delta
change: fs-group
---

Every requirement below goes to cairn/spec/requests.md, the capability of the built-in requests, whose header then reads: "How the built-in requests fail and tell time: the network and filesystem ones answer a `Result` the host fills, and time comes from the host's clock, so coroutines stay `no_std` with no clock of their own."

## ADDED Requirements

### Requirement: Filesystem requests name one path each

The `fs` module SHALL offer one request per filesystem operation, each naming one path (two for a rename or a copy), never a set of paths: whole files read and written, ranges read and written at an offset, files truncated, removed, copied and synced, directories read, created with their parents, removed (empty or recursively) and synced, paths renamed, their metadata read and canonicalized. A path SHALL be a `String` whose components are separated by `/`, which a host passes to its filesystem as is. A directory's entries SHALL carry their names only, a name that is not valid UTF-8 converted lossily, their kind with symbolic links followed, and whether the entry is itself a link. The group SHALL embed in a vocabulary as `Fs(group io_free::fs_group)`, and every request SHALL implement `Forward`, so the group forwards from any vocabulary embedding it. Locks, the clock, randomness and the identity of the process SHALL NOT be filesystem requests.

#### Scenario: A batch of paths
- GIVEN a coroutine needing the content of three files
- WHEN it reads them
- THEN it asks three `FsFileRead`, each answered on its own

#### Scenario: A layer over a filesystem coroutine
- GIVEN a layer answering the clock itself and forwarding the filesystem group below
- WHEN its inner coroutine asks every filesystem request then the clock
- THEN each request reaches the host below with what it asked, and each reply the inner coroutine as the host gave it

### Requirement: Filesystem requests fail without ending the coroutine

Every filesystem reply SHALL be a `Result` over `FsError`: `NotFound` for a missing path or parent, `AlreadyExists` for a path taken, `PermissionDenied`, `Interrupted` when the host wants the coroutine to stop, and `Failed` keeping the host's error whole as its source. A missing path SHALL fail with `NotFound`, never be answered as an empty directory or a missing flag, so the coroutine decides what it means. `FsFallible` SHALL build the failed reply of any request of the group.

#### Scenario: A file read failing
- GIVEN a coroutine reading a file
- WHEN the host answers it with its own I/O error
- THEN the coroutine gets `FsError::Failed`, whose source downcasts to the host's error

#### Scenario: A directory missing
- GIVEN a coroutine listing a directory that does not exist
- WHEN the host answers
- THEN the coroutine gets `FsError::NotFound`, and lists nothing if that is what a missing directory means to it

### Requirement: A file is written whole or at a range

`FsFileWrite` SHALL write a file's whole content, creating it or emptying the one there (`Create`), creating it only when none is there in one step (`CreateNew`, failing with `AlreadyExists`), or emptying an existing one only (`Truncate`, failing with `NotFound`), and SHALL create it readable and writable by its owner alone when asked `private`, where the platform has such permissions. `FsFileReadRange` SHALL read at most the asked length from an offset, fewer bytes meaning the end of the file. `FsFileWriteRange` SHALL write into an existing file at an offset, extending it past its end, and a write starting at or past the end that fails SHALL leave the file at its former length.

#### Scenario: A temporary file
- GIVEN a coroutine needing a private file of its own beside another
- WHEN it writes a name of its choosing with `CreateNew` and `private`
- THEN the file is created for its owner alone, or the request fails with `AlreadyExists` and the file there is untouched

#### Scenario: An append failing
- GIVEN a file of 100 bytes
- WHEN a write at offset 100 fails midway
- THEN the file is 100 bytes long again

## MODIFIED Requirements

## REMOVED Requirements
