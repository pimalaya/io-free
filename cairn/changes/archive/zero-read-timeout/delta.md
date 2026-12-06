---
cairn: delta
change: zero-read-timeout
---

## ADDED Requirements

### Requirement: A zero read timeout reads only what is there

A network read asking a zero timeout SHALL take only the bytes, or the end of the stream, already there when the host reads, waiting for none: with none, the host SHALL answer `TimedOut` at once, arming no timer.

#### Scenario: An idle connection checked before reuse
- GIVEN a connection on which the peer sent nothing and which it did not close
- WHEN a coroutine reads it with a zero timeout
- THEN the host answers `TimedOut` without waiting

## MODIFIED Requirements

## REMOVED Requirements
