---
cairn: delta
change: interruption-stops
---

## ADDED Requirements

### Requirement: An interruption stops the coroutine

`NetError::Interrupted` and `TimeInterrupted` SHALL mean that the host wants the coroutine to stop: a coroutine receiving one SHALL return at once, never absorb it and go on. Whether its stream stays usable SHALL be the protocol's to document: an interruption while waiting idle may leave the stream clean, one in the middle of an exchange leaves it to be closed.

#### Scenario: An interruption mid-exchange
- GIVEN a coroutine waiting for the reply of a command it sent
- WHEN the host answers its read `Interrupted`
- THEN the coroutine returns the error at once and its caller closes the stream

#### Scenario: An interruption while idle
- GIVEN a coroutine waiting for unsolicited data between exchanges
- WHEN the host interrupts its read or its sleep
- THEN the coroutine returns at once, the stream clean for the protocol to end or reuse

## MODIFIED Requirements

### Requirement: Time is asked of the host

The `time` module SHALL offer `TimeNow`, a monotonic duration since an origin of the host's, and `TimeSleep`, which the host MAY interrupt. Coroutines SHALL need no clock of their own.

#### Scenario: A sleep interrupted
- GIVEN a coroutine sleeping
- WHEN the host interrupts it
- THEN the coroutine gets `TimeInterrupted`

## REMOVED Requirements
