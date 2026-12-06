---
cairn: log
change: random-bytes
landed: 2026-12-06
---

# Random bytes are asked of the host

The audit of 2026-12-06 found the pim backends of io-imap and io-smtp drawing a SCRAM nonce with `rng()` inside a coroutine, under `cfg(all(feature = "scram", feature = "std"))`. The owner ruled the same day that a coroutine needing random bytes asks its host.

`random::RandomBytes` asks a number of bytes and replies with exactly that many, from a cryptographically secure source of the host's, or with a `RandomError`: `Unavailable` for a host without such a source, `Failed` keeping the host's error whole, and `Length { asked, given }`, which `Io::random_bytes` raises itself when the host gave another number of bytes, as `Io::read_until` raises `NetError::Eof`. The enum is `#[non_exhaustive]`, like the two others since the same day. `RandomIo` is the capability, and the request forwards through `forward::owned`. The crate gains no dependency: it names the request, hosts answer it. The driver, the pump and the macros did not move.

The placeholder name `RandomFill` was dropped: nothing is filled, the reply owns its bytes. `RandomBytes` names what comes back, as `TimeNow` does.

Five tests (tests/random.rs): the bytes asked reach a coroutine bound by `RandomIo` only, a host without a source says so, a failed source keeps the host's error whole, a reply of 4, 0 or 17 bytes for 16 asked fails as `Length` (seen failing against the reply handed as is), and the request forwards through a layer answering the clock itself.

Consumers to follow, none edited here: io-imap and io-smtp ask `io.random_bytes(n)` for the SCRAM nonce and drop the `std` half of its cfg; pimalaya-stream answers the request from the operating system's source; application vocabularies running those coroutines gain a `Random(RandomBytes)` entry.

Capabilities moved: requests (random bytes asked of the host, added).
