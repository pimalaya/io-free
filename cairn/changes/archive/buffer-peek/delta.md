---
cairn: delta
change: buffer-peek
---

## ADDED Requirements

### Requirement: A coroutine peeks at bytes it already holds

`Io::peek` SHALL lend the unread bytes of a stream without reading any, and the request SHALL never reach the host: the pump answers it from its own buffers. `Io::read_until` SHALL peek before its first read, so it completes on bytes an earlier read left unread without asking for more.

#### Scenario: A reply already buffered
- GIVEN a read that brought two replies, the first consumed
- WHEN the next coroutine reads its reply with `read_until`
- THEN it completes on the buffered bytes and the host receives no read

## MODIFIED Requirements

## REMOVED Requirements
