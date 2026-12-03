---
cairn: change
id: interruption-stops
status: landed
created: 2026-12-03
---

# An interruption stops the coroutine

`NetError::Interrupted` said that an interrupted read consumed nothing "so the protocol may go on", and a sleep interrupted "goes on". The IMAP port of 2026-12-03 took it at its word: an exchange absorbed a first interruption to complete its command, reported it in its output, and failed on a second one, so a host repeating the interruption still terminated. The rule lived in one protocol, without a spec, and every output carried an `interrupted` flag.

An interruption now means that the host wants the coroutine to stop: a coroutine receiving one returns at once, never absorbs it. Whether the stream stays usable is the protocol's to document: an interruption while waiting idle may leave it clean, one in the middle of an exchange leaves it to be closed. A stop asked while a coroutine is busy thus fails its exchange; the owner chose this over a read flag marking where a coroutine may stop, simpler, to be adjusted once test batteries ran.

Consumers: io-smtp has no idle wait and fails a command on any error, so nothing moves. The IMAP port drops the absorb-once rule and every `interrupted` flag; `imap_idle` and the watch return the IDLE still running when their wait is interrupted (`ImapIdling`, `Option<ImapIdling>` for the watch, none on a polling sleep), for the caller to end with DONE or to close.
