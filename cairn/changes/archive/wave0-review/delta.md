---
cairn: delta
change: wave0-review
---

## ADDED Requirements

## MODIFIED Requirements

### Requirement: A zero read timeout reads only what is there

A network read asking a zero timeout SHALL take only the bytes, or the end of the stream, already there on the stream when the host reads, waiting for none: with none, the host SHALL answer `TimedOut` at once, arming no timer. The bytes an earlier read left unread in the buffer SHALL NOT count, the host never seeing them: a coroutine asking whether any byte is there SHALL peek first, as io-http's reuse probe does.

#### Scenario: An idle connection checked before reuse
- GIVEN a connection on which the peer sent nothing and which it did not close
- WHEN a coroutine reads it with a zero timeout
- THEN the host answers `TimedOut` without waiting

#### Scenario: Unread bytes and a zero timeout
- GIVEN a stream whose buffer holds bytes an earlier read left unread, and on which nothing new came
- WHEN a coroutine reads it with a zero timeout
- THEN the host answers `TimedOut`, and the coroutine peeking first sees the unread bytes without asking the host

### Requirement: Filesystem requests name one path each

The `fs` module SHALL offer one request per filesystem operation, each naming one path (two for a rename or a copy), never a set of paths: whole files read and written, ranges read and written at an offset, files truncated, removed, copied and synced, directories read, created with their parents, removed (empty or recursively) and synced, paths renamed, their metadata read and canonicalized. A path SHALL be a `String` whose components are separated by `/`, which a host passes to its filesystem as is. A directory's entries SHALL carry their names only, a name that is not valid UTF-8 converted lossily (a request naming that lossy name reaches the file which has it, if any, never the entry listed), their kind with symbolic links followed, and whether the entry is itself a link. The group SHALL embed in a vocabulary as `Fs(group io_free::fs_group)`, and every request SHALL implement `Forward`, so the group forwards from any vocabulary embedding it. Locks, the clock, randomness and the identity of the process SHALL NOT be filesystem requests.

#### Scenario: A batch of paths
- GIVEN a coroutine needing the content of three files
- WHEN it reads them
- THEN it asks three `FsFileRead`, each answered on its own

#### Scenario: A layer over a filesystem coroutine
- GIVEN a layer answering the clock itself and forwarding the filesystem group below
- WHEN its inner coroutine asks every filesystem request then the clock
- THEN each request reaches the host below with what it asked, and each reply the inner coroutine as the host gave it

### Requirement: Filesystem requests fail without ending the coroutine

Every filesystem reply SHALL be a `Result` over `FsError`: `NotFound` for a missing path or parent, a file standing where a directory is expected counting as missing, `AlreadyExists` for a path taken, `PermissionDenied`, `Interrupted` when the host wants the coroutine to stop, and `Failed` keeping the host's error whole as its source. A missing path SHALL fail with `NotFound`, never be answered as an empty directory or a missing flag, so the coroutine decides what it means. `FsFallible` SHALL build the failed reply of any request of the group.

#### Scenario: A file read failing
- GIVEN a coroutine reading a file
- WHEN the host answers it with its own I/O error
- THEN the coroutine gets `FsError::Failed`, whose source downcasts to the host's error

#### Scenario: A directory missing
- GIVEN a coroutine listing a directory that does not exist
- WHEN the host answers
- THEN the coroutine gets `FsError::NotFound`, and lists nothing if that is what a missing directory means to it

#### Scenario: A file as a parent
- GIVEN a file `f`
- WHEN a coroutine reads the metadata of `f/cur`
- THEN it gets `FsError::NotFound`

### Requirement: A file is written whole or at a range

`FsFileWrite` SHALL write a file's whole content, creating it or emptying the one there (`Create`), creating it only when none is there in one step (`CreateNew`, failing with `AlreadyExists`), or emptying an existing one only (`Truncate`, failing with `NotFound`), and SHALL create it readable and writable by its owner alone when asked `private`, where the platform has such permissions. `FsFileReadRange` SHALL read at most the asked length from an offset, fewer bytes meaning the end of the file. `FsFileWriteRange` SHALL write into an existing file at an offset, extending it past its end, and a write starting at or past the end that fails SHALL leave the file at its former length. `FsFileCopy` onto the file itself, both paths leading to one file however spelled, SHALL be refused with `Failed`, the file left whole.

#### Scenario: A temporary file
- GIVEN a coroutine needing a private file of its own beside another
- WHEN it writes a name of its choosing with `CreateNew` and `private`
- THEN the file is created for its owner alone, or the request fails with `AlreadyExists` and the file there is untouched

#### Scenario: An append failing
- GIVEN a file of 100 bytes
- WHEN a write at offset 100 fails midway
- THEN the file is 100 bytes long again

#### Scenario: A file copied onto itself
- GIVEN a file holding `hello`
- WHEN a coroutine copies it to another spelling of its own path
- THEN the host answers `Failed`, and the file still holds `hello`

## REMOVED Requirements
