---
cairn: delta
change: fs-replaced
---

## ADDED Requirements

### Requirement: The error enums may grow

`NetError` and `FsError` SHALL be `#[non_exhaustive]`: a variant MAY be added in a minor release, and a consumer matching one of them SHALL keep a wildcard arm.

#### Scenario: A variant added
- GIVEN a consumer matching `FsError` with a wildcard arm
- WHEN a release adds a variant
- THEN the consumer builds unchanged, the new failure taking its wildcard arm

## MODIFIED Requirements

### Requirement: Filesystem requests fail without ending the coroutine

Every filesystem reply SHALL be a `Result` over `FsError`: `NotFound` for a missing path or parent, a file standing where a directory is expected counting as missing (a directory renamed over a file is no missing path: it fails with `Failed`), `AlreadyExists` for a path taken, `PermissionDenied`, `Replaced` when the path no longer leads to the file the host holds open at it, `Interrupted` when the host wants the coroutine to stop, and `Failed` keeping the host's error whole as its source. A missing path SHALL fail with `NotFound`, never be answered as an empty directory or a missing flag, so the coroutine decides what it means. A host holding a file open across requests (for a lock taken on it) SHALL answer `Replaced` to a request on the path it was held at once that path leads elsewhere or nowhere, the request having read and written nothing, so a coroutine tells it without knowing the host's own error type. `FsFallible` SHALL build the failed reply of any request of the group.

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

#### Scenario: A locked file replaced
- GIVEN a host holding a file open at a path, and another program renaming a new file over that path
- WHEN a coroutine writes a range at that path
- THEN the host answers `FsError::Replaced` and writes nothing, and the coroutine stops its update, on a host without std too

## REMOVED Requirements

None.
