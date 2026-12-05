---
cairn: delta
change: push-protocols
---

## ADDED Requirements

### Requirement: Datagrams keep their boundaries

A datagram socket SHALL be bound with `NetBind` and SHALL send with `NetSendTo`, whose reply hands the emptied buffer back so that sending at packet rate allocates nothing. The host SHALL send a datagram whole or fail. A datagram received SHALL reach the coroutine whole and alone, in one wake carrying its peer: what the coroutine leaves unconsumed SHALL be dropped once the wake returns, so the next wake starts on the next datagram. A layer SHALL move a datagram up whole, or drop it and fail the inner wait with `NetError::BufferFull` when its buffer cannot hold it, never cut it.

#### Scenario: A datagram half read
- GIVEN a coroutine consuming 2 bytes of a 4-byte datagram
- WHEN the next datagram, of 2 bytes, comes
- THEN the coroutine sees those 2 bytes only, and the buffer holds nothing once it returns

#### Scenario: A datagram larger than a layer's buffer
- GIVEN a layer whose buffer holds at most 4 bytes
- WHEN a 9-byte datagram comes below, then a 4-byte one
- THEN the inner wait fails with `BufferFull`, and the next wait sees the 4-byte datagram alone

#### Scenario: A send buffer handed back
- GIVEN a coroutine sending a datagram from a buffer of its own
- WHEN the host answers the send
- THEN the coroutine gets that buffer back, emptied, its capacity kept

### Requirement: A wait is asked again after every wake

`NetWait` SHALL end at the first of a datagram or a stream's bytes on one of its handles (at most `NET_WAIT_HANDLES`), its deadline, or a notification. The deadline SHALL be absolute, on the host's clock (`TimeNow`). Each wake the host answers SHALL carry the host's clock, so a coroutine keeps its timers as values, asks the wait again after each wake with its earliest deadline, and leaves nothing in flight to cancel. A wake the pump answers itself SHALL carry no clock (`None`), the host not having been asked. A `NetFilter` SHALL describe the datagrams a wait takes as plain data (a peer compared by address and port, a first-byte range, bytes at an offset), which a host or a layer applies without running the coroutine; bytes of a stream SHALL never be filtered.

#### Scenario: A retransmission timer
- GIVEN a coroutine waiting for a response until a deadline it computed from the last wake's clock
- WHEN the deadline passes with nothing received
- THEN the host answers `Deadline` with its clock, and the coroutine retransmits and waits again with its next deadline

#### Scenario: A peer's flow label changing
- GIVEN a wait filtering datagrams from an IPv6 peer
- WHEN a datagram comes from that address and port with another flow label
- THEN the filter takes it

### Requirement: A notification is not an interruption

`NetWoken::Notified` SHALL mean that the application has something for the coroutine, to ask with a request of its own: the coroutine SHALL go on. Only `NetError::Interrupted` SHALL stop a waiting coroutine.

#### Scenario: A notification while waiting
- GIVEN a coroutine waiting on its socket
- WHEN the host answers the wait `Notified`
- THEN the coroutine asks what it was notified of and waits again

### Requirement: A wait on unread bytes is answered by the pump

A wait whose handles hold unread bytes SHALL be answered by the pump at once, from the first such handle in the order of the wait, and SHALL never reach the host, as `Io::read_until` peeks first: a peer having nothing more to send is never waited on. The end of a stream and an empty datagram hold no byte: their wait SHALL reach the host. Through a layer, the bytes left below SHALL end the forwarded wait there, unseen by the host. A request SHALL name the handles whose unread bytes answer it (`Request::unread_handles`, none by default) and build that answer (`Request::wake`), so the pump and the driver answer it whichever way it was asked, `Io::r#yield` included, and name no request kind; `vocab!` SHALL delegate to them, at no cost for a vocabulary whose requests keep the defaults.

#### Scenario: Two messages in one wake
- GIVEN a wake on a stream bringing two messages, the coroutine consuming the first
- WHEN it waits again
- THEN the pump answers the wait with the second message, without a clock, and the host receives no wait

#### Scenario: Bytes left below a layer
- GIVEN a layer whose buffer holds 4 bytes, and a wake below bringing 10
- WHEN the inner coroutine consumes each wake whole and waits again
- THEN it sees the 10 bytes in three wakes, and the host receives one wait

#### Scenario: A wait asked as a plain request
- GIVEN a stream holding unread bytes, and a coroutine asking a wait on it with `Io::r#yield`
- WHEN the pump resumes it
- THEN the coroutine gets the bytes from `NetWait::wake`, and the host receives no wait

### Requirement: A layer picks out the requests it answers

`vocab!` SHALL implement `Yields::take` for every entry, a group's included, giving the request out of the sum or the sum back whole, and a gated entry SHALL have it under its gate only. `Driver` and `Pump` SHALL take an unsized future (`dyn Future`), so that one layer runs coroutines of several types side by side.

#### Scenario: A layer answering binds itself
- GIVEN a layer answering binds and passing every other request down
- WHEN its inner coroutine binds, then sends
- THEN `take` gives the layer the bind, and gives the send back whole to pass down

#### Scenario: A pump over a boxed coroutine
- GIVEN a coroutine boxed as `Pin<Box<dyn Future>>`
- WHEN a pump runs it
- THEN it completes as a sized one would

## MODIFIED Requirements

### Requirement: One answer per request

`Pump::resume` SHALL return each request with the `Answer` answering it, the only means to answer. Answering SHALL consume the answer, so a request gets one answer at most. A host MAY keep a request and answer it later: `Pump::answer` SHALL give the answer of the last request while it is unanswered, and none before the first request, once answered or once the coroutine completed. A request left unanswered SHALL make the next resume panic.

#### Scenario: A request dropped unanswered
- GIVEN a host dropping the answer of a read
- WHEN it resumes the pump
- THEN the resume panics with "resumed without a reply"

#### Scenario: A request kept and answered later
- GIVEN a host dropping the answer of a wait and resuming other pumps meanwhile
- WHEN it takes the answer back with `Pump::answer` and answers
- THEN the coroutine gets the reply, and `Pump::answer` gives none until the next request

### Requirement: No request but a write allocates

Driving a request through the driver and the pump SHALL allocate nothing once the host's buffers exist, whatever the request: reads, peeks, waits, clock and sleep requests. A write SHALL allocate its chunks and nothing else; a datagram sent with its buffer handed back SHALL allocate nothing. A layer forwarding requests SHALL allocate nothing of its own: a forwarded read or datagram is copied into the layer's buffer, a forwarded write's chunk goes down as it is.

#### Scenario: A thousand exchanges
- GIVEN a coroutine reading, peeking and asking the clock a thousand times, then writing a thousand times, directly or through a layer
- WHEN its host answers each request
- THEN the reads, peeks and clock requests allocate nothing, and each write allocates once

#### Scenario: A thousand datagrams
- GIVEN a coroutine echoing a thousand datagrams from one send buffer, directly or through a layer
- WHEN its host answers each wait with a datagram and hands each send buffer back
- THEN nothing is allocated but the send buffer, once

### Requirement: Layers forward what they leave alone

For a vocabulary without groups, `vocab!` SHALL generate a `forward` method on the request sum, asking the request one level down and handing the reply, error included, to the layer's own pump, and SHALL implement `Relay` so that a layer forwarding everything is written once for any vocabulary. `forward` SHALL take the answer of any vocabulary yielding its entries, so a group's sum forwards from a vocabulary embedding it. It SHALL hold entries gated by `#[cfg]`, and stay uncallable, not broken, when a request lacks `Forward`. A `Forward` SHALL be free to ask several requests below before answering once. A forwarded read SHALL take the bytes already unread below, or the end of the stream, before asking the host for more, SHALL copy as many as the layer's buffer grows to hold and leave the rest below, and SHALL answer `NetError::BufferFull` to the inner read when not a byte fits. A forwarded wait SHALL move a stream's bytes up as a forwarded read does, a datagram whole or not at all, and SHALL pass a deadline or a notification up as is. A forwarded close SHALL forget the layer's buffer for that stream. `forward` SHALL NOT fail.

#### Scenario: A layer over a session
- GIVEN a layer running a coroutine in its own pump over a vocabulary with a gated entry
- WHEN it forwards every request
- THEN the coroutine completes as if driven directly

#### Scenario: A layer's buffer full
- GIVEN a layer whose buffer for a stream reached its limit
- WHEN it forwards the inner coroutine's read
- THEN the inner coroutine gets `NetError::BufferFull`, and the bytes below stay unread

#### Scenario: A reply left below a layer
- GIVEN a peer sending a reply in one read, larger than the layer's buffer is yet, then waiting
- WHEN the inner coroutine reads the reply through the layer
- THEN it gets the whole reply and the host receives one read

#### Scenario: A wait across two layers
- GIVEN two layers forwarding every request over a coroutine waiting on a socket
- WHEN the host answers its wait with a datagram, then the next with its deadline
- THEN the coroutine sees the datagram whole, then the deadline, each with the host's clock, and no layer keeps a byte of the datagram

## REMOVED Requirements
