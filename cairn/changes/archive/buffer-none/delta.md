---
cairn: delta
change: buffer-none
---

## ADDED Requirements

### Requirement: A vocabulary that never reads needs no buffer

`ReadBufferNone` SHALL stand for the buffers of a pump whose vocabulary has no read request, and SHALL allocate nothing. Its view SHALL be empty, of a stream that did not end, so a peek through it sees no byte. Asking it for free space SHALL fail with `ReadBufferFull(0)`, so a read asked over it fails as a full buffer. An end of stream a host records without asking for space SHALL be kept until the stream is removed, so a read answered that way ends with the end of the stream instead of being asked again for ever. Recording bytes and consuming SHALL do nothing.

#### Scenario: A clock and a program
- GIVEN a vocabulary of a clock and a program run, its pump over `ReadBufferNone`
- WHEN the coroutine asks both and completes
- THEN the host answered both and nothing was allocated for the buffers

#### Scenario: A peek with no buffer
- GIVEN a pump over `ReadBufferNone`
- WHEN its coroutine peeks at a stream
- THEN it sees no byte, the stream not ended, and the host receives nothing

#### Scenario: A read asked by mistake
- GIVEN a vocabulary with a read request, its pump over `ReadBufferNone`
- WHEN the host asks free space for the read
- THEN it gets `ReadBufferFull(0)`, and the coroutine it fails the read to gets `NetError::BufferFull`

## MODIFIED Requirements

## REMOVED Requirements
