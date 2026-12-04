---
cairn: log
change: peek-or-read
landed: 2026-12-04
---

# Peek or read in one request

`Io::read_until` peeked before its first read, which cost a whole resume and poll down the future stack whenever the buffer was empty, as after every consumed reply. It now asks once: the driver hands out `CoroutineState::PeekingOr` with the handle and a function building the read, and the pump lends its buffer when bytes are unread or the stream ended, else hands the read to the host. Carrying the read itself grew the state from 40 to 48 bytes and a plain peek from 173 to 220 instructions, so the read is built only when handed out.

Instructions per iteration on x86_64 (perf, `instructions:u`), before and after: `read_until` of one byte from an empty buffer 628 to 427, NOOP on io-smtp flat-io 5 518 to 5 219, a 2 KiB session 80 992 to 78 230; a plain read 364 to 367, write 614 to 619, peek 173 to 177.

`Io::peek` is unchanged, the host answers the fallback read as any read, and `Net` gains no request. io-smtp and the IMAP port pass unchanged. Two soundness tests cover the new state; a regression test counts the polls of `read_until` on an empty buffer, 3 before, 2 after.

Capabilities moved: buffers (a coroutine peeks at bytes it already holds).
