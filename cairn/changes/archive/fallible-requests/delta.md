---
cairn: delta
change: fallible-requests
---

## ADDED Requirements

### Requirement: Network requests fail without ending the coroutine

Every network reply SHALL be a `Result` over `NetError`. The host SHALL be able to answer any network request with an error instead of dropping the pump, and the coroutine SHALL receive it at the request it asked. A `Failed` error SHALL keep the host's error whole: its source SHALL be that error, so its chain and its concrete type survive. The end of a stream SHALL NOT be an error for a plain read; `Io::read_until` SHALL fail with `Eof` when the stream ends before its closure completed.

#### Scenario: A read failing mid-command
- GIVEN a coroutine awaiting a read
- WHEN the host answers it with a failed I/O error
- THEN the coroutine gets `NetError::Failed`, whose source downcasts to the host's error

#### Scenario: A read interrupted
- GIVEN a coroutine awaiting a read with bytes left unread in the buffer
- WHEN the host answers it `Interrupted`
- THEN the coroutine gets the error and the buffer keeps every unread byte

#### Scenario: A read timing out
- GIVEN a coroutine reading with a timeout
- WHEN the host sees the timeout pass
- THEN it answers `TimedOut`, having received the timeout with the request

### Requirement: Time is asked of the host

The `time` module SHALL offer `TimeNow`, a monotonic duration since an origin of the host's, and `TimeSleep`, which the host MAY interrupt. Coroutines SHALL need no clock of their own.

#### Scenario: A sleep interrupted
- GIVEN a coroutine sleeping
- WHEN the host interrupts it
- THEN the coroutine gets `TimeInterrupted` and goes on

## MODIFIED Requirements

### Requirement: Layers forward what they leave alone

For a vocabulary without groups, `vocab!` SHALL generate a `forward` method on the request sum, asking the request one level down and handing the reply, error included, to the layer's own pump. It SHALL hold entries gated by `#[cfg]`, and stay uncallable, not broken, when a request lacks `Forward`. A forwarded read SHALL copy what the layer's buffer has room for and leave the rest below, and SHALL answer `NetError::BufferFull` to the inner read when the layer's buffer is full. A forwarded close SHALL forget the layer's buffer for that stream. `forward` SHALL NOT fail.

#### Scenario: A layer over a session
- GIVEN a layer running a coroutine in its own pump over a vocabulary with a gated entry
- WHEN it forwards every request
- THEN the coroutine completes as if driven directly

#### Scenario: A layer's buffer full
- GIVEN a layer whose buffer for a stream reached its limit
- WHEN it forwards the inner coroutine's read
- THEN the inner coroutine gets `NetError::BufferFull`, and the bytes below stay unread

## REMOVED Requirements
