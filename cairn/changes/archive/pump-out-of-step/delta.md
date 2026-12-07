---
cairn: delta
change: pump-out-of-step
---

The requirement below replaces the run guard's in cairn/spec/buffers.md.

## ADDED Requirements

## MODIFIED Requirements

### Requirement: A run dropped mid-command is told

Every `HostBuffers` SHALL carry one out-of-step flag for the whole set, read with `HostBuffers::out_of_step` and written with `HostBuffers::set_out_of_step`. A pump dropped once resumed and before its coroutine completed (an async host's timeout or `select`, a blocking host returning early, a panic unwinding through it) SHALL set the flag; a pump never resumed or completed SHALL leave it as it was, and no pump SHALL clear it. A pump nested in a live pump's answer over the same buffers SHALL run as usual. A pump started on buffers whose flag was set SHALL be refused: it SHALL answer every request touching a stream itself, unseen by the host, with `NetError::Failed` whose source is `NetOutOfStep`, SHALL lend no byte to a peek, and SHALL hand any other request to the host as usual. A request SHALL say whether it touches a stream with `Request::refuse`, `None` by default and implemented by every network request; `vocab!` SHALL delegate to it (`Vocab::refuse`), groups included. A host SHALL recover by giving up the stream for a new one, removing its bytes and clearing the flag. The flag SHALL need no lock, no atomic and no allocation; a refusal allocates its error. A future leaked instead of dropped (`mem::forget`) never drops its pump, so it leaves the flag as it was.

#### Scenario: A command timed out by the host
- GIVEN an async host lending its buffer to each run, and a command whose reply has not come
- WHEN the host drops the future of that run, then the reply comes, then it runs another command
- THEN the second command fails with `NetOutOfStep` before anything is written or read, and the reply stays on the wire

#### Scenario: A run completed
- GIVEN an async host lending its buffer to each run
- WHEN a run is pending for a while, then completes
- THEN the flag is clear and the next run runs

#### Scenario: A pump nested in an answer
- GIVEN a host answering a request with a pump of its own over the same buffers, lent through the answer (a layer run by the host, as io-pim-discovery runs its HTTP layer)
- WHEN the nested pump runs while the outer one waits for its answer
- THEN the nested pump's requests reach the host, and the flag is clear once both complete

#### Scenario: A host panicking mid-run
- GIVEN a host whose pump handed out a request
- WHEN the host panics and the pump is dropped while unwinding
- THEN the flag is set

#### Scenario: A reply left in the buffer
- GIVEN a host returning before resuming its pump, a whole reply in the buffer
- WHEN the next run peeks, then reads a line
- THEN its peek sees no byte and its read fails with `NetOutOfStep`, the reply still in the buffer

#### Scenario: A new stream
- GIVEN buffers out of step
- WHEN the host gives up the stream for a new one, removes its bytes and clears the flag
- THEN the next run runs

#### Scenario: Requests touching no stream
- GIVEN a pump over a clock vocabulary and `ReadBufferNone`, lent across runs, the first run dropped
- WHEN the next run asks the clock
- THEN the host answers it, and the flag stays set

## REMOVED Requirements
