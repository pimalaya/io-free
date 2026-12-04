---
cairn: change
id: buffer-shrink
status: landed
created: 2026-12-04
---

# A grown buffer gives its memory back

A `ReadBuffer` doubles while a coroutine holds more unread bytes than it has room for, up to the host's limit, but it never shrank: once grown for the largest reply a stream ever brought, it kept that size for the stream's life, consumed or not, and `remove` only reset its offsets. On a phone holding an IMAP session open with a limit sized for large literals (around 100 MiB), one large message left that much memory behind while the session sat idle, inviting the OS to kill the process. The night audit of 2026-12-03 found it from the Android angle.

The buffer now remembers its initial capacity. Once consuming leaves no more unread bytes than half that capacity, it moves them to the front and shrinks back to it; removing the stream shrinks it too. It shrinks in `consume`, which the pump calls after each resume, so the memory goes back while the stream is idle rather than at the next read. `ReadBuffers` gets it per stream, through the `ReadBuffer` of each.

The half is a hysteresis. Shrinking as soon as the unread bytes fit the capacity (the verifier's first version) costs nothing for coroutines consuming whole replies, but a coroutine needing a lookahead just above the capacity and consuming in small steps would shrink the buffer at each step and grow it again at the next read, an O(capacity) copy per step. With the half, unread bytes must drop by at least half the capacity between a growth and a shrink, so each shrink and regrowth is paid by that many bytes consumed, linear in the bytes read. A reply still being read, its unread bytes above half the capacity, keeps its memory; bytes pipelined after a large reply keep it only while they exceed that half.

Consumers: io-smtp and the IMAP port see no API change and no behaviour change beyond the memory held; their suites pass unchanged.
