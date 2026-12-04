---
cairn: log
change: buffer-shrink
landed: 2026-12-04
---

# A grown buffer gives its memory back

A `ReadBuffer` grown for the largest reply a stream ever brought kept that size for the stream's life, so a phone holding an IMAP session open kept a large literal's worth of memory while idle. The night audit of 2026-12-03 found it from the Android angle.

The buffer remembers its initial capacity and, in `consume` and `remove`, shrinks back to it once its unread bytes fit in half of it, moving them to the front. The half is a hysteresis, so a coroutine hovering about the capacity does not shrink and regrow the buffer at each step. A reply still being read keeps its memory. Five buffer tests cover it, three failing on the old tree and one on the version without hysteresis. io-smtp and the IMAP port pass unchanged.

Capabilities moved: buffers (a grown buffer gives its memory back).
