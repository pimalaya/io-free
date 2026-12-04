---
cairn: change
id: peek-or-read
status: landed
created: 2026-12-04
---

# Peek or read in one request

`Io::read_until` peeked before its first read, so that bytes an earlier read left unread were not waited on. In the request-reply case the buffer is empty after each consumed reply, and the peek was then a whole extra resume: the pump lent an empty view, the coroutine was polled down its whole future stack to see it, then asked the read. The night audit of 2026-12-03 measured it at 173 instructions per exchange, the largest core cost left on an SMTP NOOP once its parsing was fixed.

`read_until` now asks once, to peek or read. The driver hands it out as `CoroutineState::PeekingOr`, with the handle and a function building the read. The pump lends its buffer when bytes are unread or the stream ended, exactly as for a peek, and otherwise hands the read to the host, which answers it as any read. The read is built only then, so the state stays as small as before and the other requests pay no size growth.

The rulings of 2026-12-03 hold: `Io::peek` is unchanged and never reaches the host, and the host answers the fallback read through `Answer` like any other. No request kind is added to `Net`, so hosts match nothing new.

Consumers: io-smtp's reply loops and the IMAP port's exchanges gain it through `read_until`, with no code change. A code matching `CoroutineState` exhaustively, which only a host driving a `Driver` by hand does, gains one arm. A `read_until` closure is no longer called on an empty, unfinished view before the first read: only a closure that completes on no bytes at all sees the difference, and it then waits for that read.
