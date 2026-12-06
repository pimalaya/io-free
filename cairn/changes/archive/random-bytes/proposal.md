---
cairn: change
id: random-bytes
status: landed
created: 2026-12-06
---

# Random bytes are asked of the host

## Why

The audit of 2026-12-06 found the pim backends of io-imap and io-smtp drawing a SCRAM nonce with `rng()` inside a coroutine (io-imap src/pim.rs, io-smtp src/pim.rs, each under `cfg(all(feature = "scram", feature = "std"))`): I/O done by a coroutine, which needs std. The owner ruled on 2026-12-06 that a coroutine needing random bytes asks its host for them, as it asks the clock.

## What

A `random` module beside `time` and `process`:

- `RandomBytes`, a request asking a number of bytes and replying with exactly that many, from a cryptographically secure source of the host's, or with a `RandomError`.
- `RandomError`, written by hand and `#[non_exhaustive]`: `Unavailable` (the host has no such source), `Length { asked, given }` (the host gave another number of bytes), `Failed` keeping the host's error whole.
- `Io::random_bytes(len)`, which raises `Length` itself, as `Io::read_until` raises `NetError::Eof`: a short reply never passes for a nonce.
- `RandomIo`, the capability, as `TimeIo` is one.
- A `Forward` impl through `forward::owned`, the reply owning its bytes.

io-free names the request only and gains no dependency: a host answers it with its platform's source. A host without one answers `Unavailable`, never weaker bytes.

## Consumers

- io-imap and io-smtp: the pim SASL coroutine asks `io.random_bytes(n)` and encodes the nonce itself, bound by `RandomIo`, in place of `rng()`; the `std` half of its cfg goes. Their vocabularies and their std clients gain the request.
- pimalaya-stream: a host answering `RandomBytes` from the operating system's source (a dependency there, the owner's to pick).
- Every application vocabulary running those coroutines gains a `Random(RandomBytes)` entry.

## Risks

- A host answering from a source that is not cryptographically secure breaks every nonce drawn from it, and nothing in the core can tell: the contract is the request's documentation and the spec.
