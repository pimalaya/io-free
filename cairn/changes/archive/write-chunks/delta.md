---
cairn: delta
change: write-chunks
---

## ADDED Requirements

## MODIFIED Requirements

### Requirement: Requests own their data, replies borrow

A request SHALL own its data and outlive nothing of the coroutine, so the host MAY keep it as long as it likes. A write SHALL carry at most `WRITE_CHUNK` bytes, larger writes being split into several requests. `Io::write` SHALL allocate each chunk once, at its final size, after the previous chunk was answered. `Io::write_owned` SHALL hand a buffer of at most `WRITE_CHUNK` bytes to the host as is, without copying it. A reply MAY borrow the host's buffers and SHALL NOT outlive the closure seeing it.

#### Scenario: A large message written
- GIVEN a coroutine writing a message larger than `WRITE_CHUNK`
- WHEN the host answers each write
- THEN it receives the message in chunks of at most `WRITE_CHUNK` bytes, and no more than one chunk is copied at a time

#### Scenario: A message written in many pieces
- GIVEN a coroutine writing a message larger than `WRITE_CHUNK` split into many pieces
- WHEN the host answers each write
- THEN each chunk was allocated once, with a capacity equal to its length, and no chunk was reallocated

#### Scenario: An owned buffer written
- GIVEN a coroutine writing a buffer of its own of at most `WRITE_CHUNK` bytes with `Io::write_owned`
- WHEN the host receives the request
- THEN it holds that very buffer, and nothing was allocated

#### Scenario: A request abandoned within its poll
- GIVEN a coroutine polling a write once, then dropping or leaking it and its buffer within the same poll
- WHEN the host receives the request
- THEN it reads the bytes the coroutine wrote, never freed memory

## REMOVED Requirements
