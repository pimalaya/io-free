---
cairn: tasks
change: push-protocols
---

# Tasks

Not started: waits for the owner, after io-smtp is green and the core is renamed io-free.

- [ ] `Yields::take` and `?Sized` futures; tests for plain, grouped and cfg entries, a pump over `dyn Future`; Miri in both models
- [ ] `Pump::answer`; answered once, None before a request and after completion, a kept request never answered still panics; extend the driver spec's one-answer requirement
- [ ] The datagram group (`NetBind`, `NetSendTo`, `NetWait`), its forwards, `Answer::received` and `Answer::streamed`; shrink `NetWaitFor` and drop the drain's second shrink first, then measure; tests/datagram.rs and a zero-allocation guard per datagram, directly and through a layer; spec requirements on datagram boundaries, waits asked again after every wake, notifications not being interruptions
- [ ] A wait on a stream with unread bytes answered by the pump, as read_until peeks first; a layer copying in several steps; a test where bytes left below never reach the host
- [ ] The mux brick: the simulator sweep across shapes with its mutation test, IDLE children, interruption reaching every child, Miri; document that a datagram with no waiting taker is dropped
- [ ] The simulator as the push test harness, driving coroutines directly (no sansio bridge, owner ruling 2026-12-04)
- [ ] Docs: a Push protocols section in the src/lib.rs header, spec folds, log, CHANGELOG
