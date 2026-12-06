---
cairn: log
change: fs-replaced
landed: 2026-12-06
---

# A replaced path, and error enums that may grow

The audit of 2026-12-06 found io-mbox telling "the mbox was replaced behind its locks" by downcasting `FsError::Failed` to a `std::io::Error` of kind `StaleNetworkFileHandle`, under its `std` feature: the one host building that error is pimalaya-stream's `FsHost`, and a host without std had no way to say it.

`FsError::Replaced` says it: the path no longer leads to the file the host holds open at it, the request having read and written nothing. It carries nothing and has no source. `FsError` and `NetError` are now `#[non_exhaustive]`, by the owner's ruling of 2026-12-06, which reverses for these two enums the earlier rule against the attribute: the libraries go 1.0.0 at the coming merge, and a variant such as this one must not break them again. The driver, the pump and the macros did not move.

One test covers the variant: a host answering it to a ranged write reaches the coroutine as `Replaced` through a layer forwarding the group, with its message and no source, while a `Failed` of kind `StaleNetworkFileHandle` beside it stays `Failed`.

Consumers to follow, neither edited here: pimalaya-stream's `fs_held_stale` (src/fs.rs) answers `FsError::Replaced`, and io-mbox's `replaced` (src/coroutine.rs) matches it without its `cfg(feature = "std")`. No file of the family names the five variants of either enum, so the attribute breaks no match today.

Capabilities moved: requests (a replaced path, modified; error enums that may grow, added).
