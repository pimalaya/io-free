---
cairn: delta
change: owned-requests
---

## ADDED Requirements

## MODIFIED Requirements

### Requirement: Requests own their data, replies borrow

A request SHALL own its data and outlive nothing of the coroutine, so the host MAY keep it as long as it likes. A write SHALL carry at most `WRITE_CHUNK` bytes, larger writes being split into several requests. A reply MAY borrow the host's buffers and SHALL NOT outlive the closure seeing it.

#### Scenario: A large message written
- GIVEN a coroutine writing a message larger than `WRITE_CHUNK`
- WHEN the host answers each write
- THEN it receives the message in chunks of at most `WRITE_CHUNK` bytes, and no more than one chunk is copied at a time

#### Scenario: A request abandoned within its poll
- GIVEN a coroutine polling a write once, then dropping it and its buffer within the same poll
- WHEN the host receives the request
- THEN it reads the bytes the coroutine wrote, never freed memory

## REMOVED Requirements

### Requirement: Borrowing without copying
