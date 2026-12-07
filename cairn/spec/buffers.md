---
cairn: spec
capability: buffers
status: current
---

# Buffers

How a host holds the bytes it reads for its coroutines: one buffer per stream, lent to the coroutine through a view, growing up to a limit the host sets.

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

### Requirement: Unread bytes survive the coroutine

Bytes a coroutine did not consume SHALL stay in the buffer for the next coroutine on the same stream, a buffer lent to the pump outliving it. Closing a stream SHALL forget its bytes.

#### Scenario: Two replies in one read
- GIVEN a read bringing the end of one reply and the start of the next
- WHEN the first coroutine consumes its reply and completes
- THEN the next coroutine on that stream starts from the remaining bytes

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

### Requirement: A coroutine peeks at bytes it already holds

`Io::peek` SHALL lend the unread bytes of a stream without reading any, and the request SHALL never reach the host: the pump answers it from its own buffers. `Io::read_until` SHALL look at the unread bytes before its first read, in the same request: the pump SHALL lend them when there are some or the stream ended, so it completes on bytes an earlier read left unread without asking for more, and SHALL otherwise hand the read to the host at once, with no resume spent on an empty buffer.

#### Scenario: A reply already buffered
- GIVEN a read that brought two replies, the first consumed
- WHEN the next coroutine reads its reply with `read_until`
- THEN it completes on the buffered bytes and the host receives no read

#### Scenario: Nothing buffered
- GIVEN a stream whose every read byte was consumed
- WHEN a coroutine reads its reply with `read_until`
- THEN the host receives the read at the first resume, the coroutine polled once for it

### Requirement: A view advances as it consumes

`ReadView::data` SHALL show the unread bytes the view has not consumed yet, so consuming moves its start. Consuming past the end SHALL saturate.

#### Scenario: Several messages in one view
- GIVEN a view holding two whole messages and the start of a third
- WHEN the closure consumes the first message, then the second
- THEN `data` starts at the second message, then at the third, and the host keeps the third for the next read

### Requirement: No unread byte crosses a TLS upgrade

`Io::tls_upgrade` and `Io::tls_accept` SHALL refuse the handshake with `NetError::Failed`, its source `TlsUpgradeUnread`, while the stream holds any unread byte, and the host SHALL NOT see it. Through a layer, each level SHALL check its own buffer.

#### Scenario: Plaintext past the reply to STARTTLS
- GIVEN a read bringing the reply to STARTTLS and bytes past it
- WHEN the coroutine consumes the reply and asks the upgrade
- THEN it gets the refusal and the host receives no upgrade

#### Scenario: Plaintext pipelined past STARTTLS
- GIVEN a server reading STARTTLS and a command pipelined after it in one read
- WHEN the server consumes STARTTLS and accepts TLS
- THEN it gets the refusal and the host receives no accept

#### Scenario: Plaintext left below a layer
- GIVEN a layer whose buffer holds the reply only, the bytes past it waiting below
- WHEN the inner coroutine, seeing no unread byte, asks the upgrade or the accept
- THEN the layer refuses it and the host receives no handshake

### Requirement: A layer's buffer lives as long as its stream

A forwarded read SHALL move the bytes it takes below, already unread there or read, into the layer's buffer, consuming them below. A layer's buffer for a stream SHALL therefore live as long as the stream, lent to each of its pumps like the host's, so the bytes a coroutine left unread reach the next coroutine run by a layer on that stream.

#### Scenario: Two layers in turn over one stream
- GIVEN a read below bringing two replies at once
- WHEN a layer over a lent buffer runs a coroutine consuming the first reply, then another layer over the same buffer runs the next coroutine
- THEN the next coroutine completes on the second reply and the host receives one read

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
