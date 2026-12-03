---
cairn: change
id: buffer-peek
status: landed
created: 2026-12-03
---

# Peek at the buffer

A coroutine sees the host's buffer only in the reply to a read, and a read asks the host for more bytes first. When the bytes it needs already arrived with an earlier read, past what that read's closure consumed, the coroutine still asks for more, and blocks on a stream whose peer has nothing more to send. The IMAP port of 2026-12-03 met it on a real stream: a server sends the IDLE continuation request and `* 2 EXISTS` at once, then nothing until DONE, and the watch waited forever.

A coroutine can now peek: `Io::peek` lends the unread bytes of a stream without reading any. The peek never reaches the host. The driver hands it out as `CoroutineState::Peeking`, and the pump answers it from its own buffers, then resumes. It needs no vocabulary entry. `Io::read_until` peeks first, so a loop reading until complete never waits on bytes it already holds.

Consumers: none needs to change, the pump answering for them; io-smtp's reply loops and the IMAP port's exchanges gain the peek through `read_until`, and the port's IDLE wait peeks before reading, which replaces its protocol-level workaround.
