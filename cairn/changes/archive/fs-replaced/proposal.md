---
cairn: change
id: fs-replaced
status: landed
created: 2026-12-06
---

# A replaced path, and error enums that may grow

## Why

The audit of 2026-12-06 found that io-mbox decides "the mbox was replaced behind its locks" by downcasting `FsError::Failed` to a `std::io::Error` of kind `StaleNetworkFileHandle`, under its `std` feature (io-mbox src/coroutine.rs, `replaced`). pimalaya-stream's `FsHost` builds that error when the path a file was held at no longer leads to it (stream src/fs.rs, `fs_held_stale`). A host without std cannot say it, so the check never fires there and the coroutine takes the refusal for a plain filesystem failure.

`FsError` and `NetError` are also closed enums: the variant added here would break every exhaustive match, and so would the next one after the libraries reach 1.0.0. The owner ruled on 2026-12-06 that both are `#[non_exhaustive]`.

## What

- `FsError::Replaced`: the path no longer leads to the file the host holds open at it (another program renamed, removed or replaced it), the request having done nothing. It is named after what the host observed, as `NotFound` and `AlreadyExists` are, and carries nothing: the coroutine knows the path it asked.
- `FsError` and `NetError` are `#[non_exhaustive]`: a consumer matching them keeps a wildcard arm.

## Consumers

- pimalaya-stream: `fs_held_stale` (src/fs.rs) answers `FsError::Replaced` instead of `FsError::failed` of an `io::Error` of kind `StaleNetworkFileHandle`; the module header, the `FsHost` and `FsHost::hold` docs and the `stale` helper of tests/fs.rs follow.
- io-mbox: `replaced` (src/coroutine.rs) becomes `matches!(err, FsError::Replaced)`, without its `cfg(feature = "std")`.
- No consumer matches either enum exhaustively today (no file of the family names the five variants of one of them), so the attribute moves none.
