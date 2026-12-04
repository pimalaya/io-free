---
cairn: delta
change: buffer-shrink
---

## ADDED Requirements

### Requirement: A grown buffer gives its memory back

A buffer grown past its initial capacity SHALL shrink back to it once consuming leaves no more unread bytes than half that capacity, keeping those bytes, and once its stream is removed. A buffer whose unread bytes exceed half its capacity SHALL keep its size, so a coroutine holding about the capacity unread does not shrink and grow it at each step.

#### Scenario: An idle session after a large message
- GIVEN a buffer grown to read one large reply
- WHEN the coroutine consumes the reply and the stream sits idle
- THEN the host's buffer is back to its initial capacity, any bytes left after the reply kept

#### Scenario: Unread bytes about the capacity
- GIVEN a grown buffer whose coroutine consumes in small steps, keeping more than half the capacity unread
- WHEN it consumes each step
- THEN the buffer keeps its size until the unread bytes fit in half the capacity

## MODIFIED Requirements

## REMOVED Requirements
