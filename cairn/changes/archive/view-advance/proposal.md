---
cairn: change
id: view-advance
status: landed
created: 2026-12-03
---

# A view advances as it consumes

`ReadView::consume` adds up what a closure consumed, but `ReadView::data` kept showing every unread byte, the consumed ones included. A closure taking several messages from one view had to keep an offset of its own next to the view's, and reading `data` after `consume` gave bytes already taken. The IMAP port of 2026-12-03 tracked such an offset in both its exchange and its IDLE wait.

`ReadView::data` now starts past what the view consumed, so a closure frames messages one after the other on `data` alone. Consuming past the end still saturates.

Consumers: io-smtp reads `data` before consuming, so nothing moves; the IMAP port drops its two offsets. A closure that reads `data` after `consume` and expects the consumed bytes back sees fewer bytes: two core tests did so and were reordered.
