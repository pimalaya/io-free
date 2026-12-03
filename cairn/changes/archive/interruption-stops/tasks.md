---
cairn: tasks
change: interruption-stops
---

# Tasks

- [x] Docs of `NetError::Interrupted` and `TimeInterrupted`: the coroutine stops at once, the stream's state the protocol's
- [x] Spec: the requirement and its two scenarios; the sleep scenario no longer goes on
- [x] IMAP port: absorb-once rule and `interrupted` flags removed; `imap_idle` and the watch return the IDLE still running; tests failing first against the absorb-once rule
- [x] IMAP port tokio host: a stop asked mid-exchange fails the watch, the state accounting for the change handed over
- [ ] Miri on the whole suite, with the evening run
- [x] Fold into spec, log, archive; CHANGELOG
