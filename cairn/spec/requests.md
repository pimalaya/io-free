---
cairn: spec
capability: requests
status: current
---

# Requests

How the built-in requests fail and tell time: the network ones answer a `Result` the host fills, and time comes from the host's clock, so coroutines stay `no_std` with no clock of their own.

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
