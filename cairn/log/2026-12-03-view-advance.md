---
cairn: log
change: view-advance
landed: 2026-12-03
---

# A view advances as it consumes

`ReadView::data` kept showing the bytes `ReadView::consume` had already taken, so a closure framing several messages in one view carried an offset of its own; the IMAP port did so twice. `consume` now moves the start of `data`, still saturating at the end.

io-smtp reads `data` before consuming and did not change. The IMAP port dropped its offsets in the exchange and the IDLE wait. Two core tests read `data` after consuming, expecting the consumed bytes, and were reordered.

Capabilities moved: buffers (a view advances as it consumes).
