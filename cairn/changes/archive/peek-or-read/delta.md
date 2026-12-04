---
cairn: delta
change: peek-or-read
---

## ADDED Requirements

## MODIFIED Requirements

### Requirement: A coroutine peeks at bytes it already holds

`Io::peek` SHALL lend the unread bytes of a stream without reading any, and the request SHALL never reach the host: the pump answers it from its own buffers. `Io::read_until` SHALL look at the unread bytes before its first read, in the same request: the pump SHALL lend them when there are some or the stream ended, so it completes on bytes an earlier read left unread without asking for more, and SHALL otherwise hand the read to the host at once, with no resume spent on an empty buffer.

#### Scenario: A reply already buffered
- GIVEN a read that brought two replies, the first consumed
- WHEN the next coroutine reads its reply with `read_until`
- THEN it completes on the buffered bytes and the host receives no read

#### Scenario: Nothing buffered
- GIVEN a stream whose every read byte was consumed
- WHEN a coroutine reads its reply with `read_until`
- THEN the host receives the read at the first resume, the coroutine polled once for it

## REMOVED Requirements
