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
- THEN the coroutine gets `TimeInterrupted`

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

### Requirement: A TLS session names its target and its protocols

A TLS upgrade SHALL ask the stream, the name the server's certificate must carry and the application protocols offered through ALPN; an implicit TLS endpoint SHALL carry its ALPN protocols beside its host, which is the certificate name. The host SHALL verify the asked name, never the one it connected to, and SHALL offer the asked protocols, none skipping ALPN. A host unable to verify the asked name SHALL fail the request.

#### Scenario: An upgrade through a proxy layer
- GIVEN a layer opening an implicit TLS session to `imap.example.org` through an HTTP CONNECT proxy
- WHEN it connects to the proxy in TCP, tunnels, then upgrades
- THEN the upgrade asks `imap.example.org` and the session's ALPN protocols, so the host never verifies the proxy's name

#### Scenario: One host for several protocols
- GIVEN a host shared by coroutines of two protocols
- WHEN each opens a TLS session
- THEN each request carries its own ALPN protocols, and the host offers those of the session that asked
