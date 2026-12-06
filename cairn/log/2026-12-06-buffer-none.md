---
cairn: log
change: buffer-none
landed: 2026-12-06
---

# No buffer for a vocabulary that never reads

`Pump::new` takes a `HostBuffers` whatever the vocabulary, so a pump whose vocabulary has no read request got a buffer no byte ever reaches: the audit of 2026-12-06 counted twenty sites of the family outside tests building `ReadBuffer::new(1, 1)` for it, one heap allocation per pump.

`buffer::ReadBufferNone` is a `HostBuffers` holding only the count a `ReadView` borrows. It allocates nothing, lends an empty view of a stream that did not end, refuses free space with `ReadBufferFull(0)`, keeps an end of stream a host records without asking for space (so a read answered that way ends instead of being asked again for ever) and ignores the rest; it is built with `ReadBufferNone::default()`. The type, the src/lib.rs header and the spec say when to use it. The driver, the pump and the macros did not move.

Four tests cover it: a vocabulary of a clock and a program runs to completion over it, a peek through it sees an empty view, a read asked over it by mistake fails as `NetError::BufferFull`, and a pump over it allocates nothing, where the same test over `ReadBuffer::new(1, 1)` counts one allocation.

No consumer has to change. The sites building the dummy buffer (io-http, io-maildir, io-vdir, io-smtp, io-oauth, io-gmail, io-gcal, io-gpeople, io-gtasks, io-msgraph, Himalaya) follow once this is pushed and their pins re-locked.

Capabilities moved: buffers (a vocabulary that never reads needs no buffer, added).
