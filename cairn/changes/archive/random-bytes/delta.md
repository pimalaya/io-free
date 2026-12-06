---
cairn: delta
change: random-bytes
---

The requirement below goes to cairn/spec/requests.md, whose header then reads: "How the built-in requests fail, tell time and draw random bytes: the network and filesystem ones answer a `Result` the host fills, and time and randomness come from the host, so coroutines stay `no_std` with no clock and no source of randomness of their own."

## ADDED Requirements

### Requirement: Random bytes are asked of the host

The `random` module SHALL offer `RandomBytes`, which asks a number of bytes: the host SHALL reply with exactly that many, drawn from a cryptographically secure source, or with a `RandomError`. A host without such a source SHALL answer `Unavailable`, never bytes from a weaker one, and a source failing SHALL be `Failed`, keeping the host's error whole as its source. `Io::random_bytes` SHALL fail with `Length` when the host gave another number of bytes than asked, so a short reply never reaches the coroutine as its bytes. `RandomError` SHALL be `#[non_exhaustive]`. Coroutines SHALL need no source of randomness of their own, and the core SHALL name the request only, depending on no crate to answer it. The request SHALL implement `Forward`, its reply going up as is.

#### Scenario: A nonce drawn
- GIVEN a coroutine needing an 18-byte nonce
- WHEN it asks `Io::random_bytes(18)`
- THEN the host is asked 18 bytes once, and the coroutine gets the 18 bytes it drew

#### Scenario: A host without a source
- GIVEN a host with no cryptographically secure source
- WHEN a coroutine asks random bytes
- THEN the host answers `RandomError::Unavailable`, and the coroutine fails its exchange instead of the host panicking

#### Scenario: A short reply
- GIVEN a coroutine asking 16 random bytes
- WHEN the host answers 4
- THEN the coroutine gets `RandomError::Length { asked: 16, given: 4 }`

## MODIFIED Requirements

None.

## REMOVED Requirements

None.
