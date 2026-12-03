---
cairn: log
change: buffer-peek
landed: 2026-12-03
---

# Peek at the buffer

A coroutine saw the host's buffer only in the reply to a read, which asks for more bytes first, so bytes an earlier read left unread could not be looked at without waiting on the peer. The IMAP port met it on a real stream: the server sends the IDLE continuation request and `* 2 EXISTS` together, then nothing until DONE, and the watch blocked.

`Io::peek` lends the unread bytes of a stream without reading any. The `Peek` future puts a peek in the slot, the driver hands it out as `CoroutineState::Peeking`, and `Driver::lend` answers it with a view; the pump does so from its own buffers inside `resume`, so no host sees a peek and no vocabulary declares it. `Io::read_until` peeks before its first read. A layer's pump answers its inner coroutine's peeks the same way.

Misuse panics as for replies: a view lent to a request or a reply handed to a peek is a reply of another kind, a peek resumed with nothing has no reply, a view never read and a coroutine completing with a peek in flight panic. The IMAP port's IDLE wait now peeks first, which replaced its protocol-level workaround; its regression test fails without either.

Capabilities moved: buffers (a coroutine peeks at bytes it already holds).
