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

### Requirement: A coroutine peeks at bytes it already holds

`Io::peek` SHALL lend the unread bytes of a stream without reading any, and the request SHALL never reach the host: the pump answers it from its own buffers. `Io::read_until` SHALL peek before its first read, so it completes on bytes an earlier read left unread without asking for more.

#### Scenario: A reply already buffered
- GIVEN a read that brought two replies, the first consumed
- WHEN the next coroutine reads its reply with `read_until`
- THEN it completes on the buffered bytes and the host receives no read

### Requirement: A view advances as it consumes

`ReadView::data` SHALL show the unread bytes the view has not consumed yet, so consuming moves its start. Consuming past the end SHALL saturate.

#### Scenario: Several messages in one view
- GIVEN a view holding two whole messages and the start of a third
- WHEN the closure consumes the first message, then the second
- THEN `data` starts at the second message, then at the third, and the host keeps the third for the next read
