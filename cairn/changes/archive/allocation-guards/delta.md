---
cairn: delta
change: allocation-guards
---

## ADDED Requirements

### Requirement: No request but a write allocates

Driving a request through the driver and the pump SHALL allocate nothing once the host's buffers exist, whatever the request: reads, peeks, clock and sleep requests. A write SHALL allocate its chunks and nothing else. A layer forwarding requests SHALL allocate nothing of its own: a forwarded read is copied into the layer's buffer, a forwarded write's chunk goes down as it is.

#### Scenario: A thousand exchanges
- GIVEN a coroutine reading, peeking and asking the clock a thousand times, then writing a thousand times, directly or through a layer
- WHEN its host answers each request
- THEN the reads, peeks and clock requests allocate nothing, and each write allocates once

## MODIFIED Requirements

### Requirement: Bounded growth

A buffer SHALL double when unread bytes fill it, up to its limit, compacting consumed bytes first. Its capacity SHALL never exceed its limit, whatever its starting capacity. Past the limit, asking for free space SHALL fail with `ReadBufferFull`, never grow.

#### Scenario: A peer sending without end
- GIVEN a coroutine that never consumes what it reads
- WHEN the peer keeps sending
- THEN the host's buffer stops at its limit and the host gets `ReadBufferFull`

#### Scenario: A limit off the doubling
- GIVEN a buffer of 4096 bytes with a limit of 5000
- WHEN a peer fills it until it refuses more
- THEN it holds 5000 bytes, not 8192

## REMOVED Requirements
