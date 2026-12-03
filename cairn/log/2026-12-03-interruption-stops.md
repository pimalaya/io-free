---
cairn: log
change: interruption-stops
landed: 2026-12-03
---

# An interruption stops the coroutine

`NetError::Interrupted` and `TimeInterrupted` now mean that the host wants the coroutine to stop: it returns at once and never absorbs one. The protocol documents whether its stream stays usable: clean after an idle wait, to be closed mid-exchange. The core changed only in docs and spec; the rule it replaces, absorbing a first interruption to complete a command, lived in the IMAP port.

The IMAP port lost that rule and its `interrupted` flags. `imap_idle` and the watch return the IDLE still running when their wait is interrupted, for the caller to send DONE or close. Its tokio host shows the cost the owner accepted: a stop asked while the watch hands over a change interrupts the read of the next IDLE command, and the watch fails mid-exchange, its state still accounting for the change. io-smtp did not change.

Capabilities moved: requests (an interruption stops the coroutine; a sleep interrupted no longer goes on).
