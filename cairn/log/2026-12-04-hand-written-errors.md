---
cairn: log
change: hand-written-errors
landed: 2026-12-04
---

# Errors written by hand

Following the guidelines crate-008 and crate-009, `ReadBufferFull`, `TlsUpgradeUnread` and `TimeInterrupted` lost their thiserror derive for hand-written `Display` and `Error` impls, messages unchanged. `NetError` was already hand-written and already printed its own level only. thiserror left the crate, which now has no dependency. The existing tests pin every message and source and pass unchanged, as do io-smtp and the IMAP port.

Capabilities moved: none.
