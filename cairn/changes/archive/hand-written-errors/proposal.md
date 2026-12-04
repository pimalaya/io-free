---
cairn: change
id: hand-written-errors
status: landed
created: 2026-12-04
---

# Errors written by hand

The Pimalaya guidelines now ask for hand-written errors (crate-008: no derive crate, each error with its own `core::fmt::Display` and `core::error::Error` impls) and for messages describing their own level only (crate-009: a wrapped error is returned by `source()` and never printed in its parent's message).

`NetError` was already written by hand and already follows crate-009. `ReadBufferFull`, `TlsUpgradeUnread` and `TimeInterrupted` derived theirs through thiserror. They get their own impls, with the same messages: none of them wraps another error, and the numbers they print are their own fields, not a cause. thiserror leaves the crate, which now has no dependency.

No requirement of the spec names an error message, so the spec does not move.

Consumers: io-smtp and the IMAP port see no API change and no message change; their suites pass unchanged.
