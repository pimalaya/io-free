---
cairn: spec
capability: buffers
status: current
---

# Buffers

How a host holds the bytes it reads for its coroutines: one buffer per stream, lent to the coroutine through a view, growing up to a limit the host sets.

### Requirement: Bounded growth

A buffer SHALL double when unread bytes fill it, up to its limit, compacting consumed bytes first. Past the limit, asking for free space SHALL fail with `ReadBufferFull`, never grow.

#### Scenario: A peer sending without end
- GIVEN a coroutine that never consumes what it reads
- WHEN the peer keeps sending
- THEN the host's buffer stops at its limit and the host gets `ReadBufferFull`

### Requirement: Unread bytes survive the coroutine

Bytes a coroutine did not consume SHALL stay in the buffer for the next coroutine on the same stream, a buffer lent to the pump outliving it. Closing a stream SHALL forget its bytes.

#### Scenario: Two replies in one read
- GIVEN a read bringing the end of one reply and the start of the next
- WHEN the first coroutine consumes its reply and completes
- THEN the next coroutine on that stream starts from the remaining bytes
