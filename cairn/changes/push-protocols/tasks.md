---
cairn: tasks
change: push-protocols
---

# Tasks

Ported onto the working tree on 2026-12-04, uncommitted, for the owner to review: the change stays active, its log is not written and it is not archived until the owner has reviewed and committed it. The spec is folded already (delta.md lists what moved); Miri runs tonight.

- [x] `Yields::take` and `?Sized` futures; tests for plain, grouped and cfg entries (tests/macros.rs, tests/datagram.rs), a pump over `dyn Future`
- [ ] Miri in both models over the whole suite (tonight)
- [x] `Pump::answer`; answered once, None before a request, after an answer and after completion, a kept request never answered still panics; the driver spec's one-answer requirement extended
- [x] The datagram group (`NetBind`, `NetSendTo`, `NetWait`), its forwards, `Answer::received` and `Answer::streamed`; tests/datagram.rs and a zero-allocation guard per datagram, directly and through a layer (tests/allocations.rs); spec requirements on datagram boundaries, waits asked again after every wake, notifications not being interruptions
- [x] Shrink `NetWaitFor`: 4 inline handles instead of 8, 12 filter bytes instead of 16, a one-byte offset, the peer kept as address and port (an IPv6 flow label no longer breaks a match); `NetWaitFor` 112 to 72 bytes, the request sum of a vocabulary with the wait 112 to 80 (a pull one stays at 40); the reply sum stays at 88
- [x] Drop the drain's second shrink: a datagram's rest is dropped in one consume; with the smaller wait, about 1164 to 1021 instructions per datagram echoed (wait and send, callgrind slope, after the hooks below)
- [x] A wait on a stream with unread bytes answered by the pump, as read_until peeks first, the first such handle in order; the end of a stream and an empty datagram still reach the host; a layer copying in several steps; a test where bytes left below never reach the host
- [x] The generic core names no request kind: `Request::unread_handles` and `Request::wake`, two hooks with neutral defaults that `NetWait` implements; `vocab!` delegates to them through an inherent `unread_handles` on each request sum, a group's sum answering for its own; driver.rs, pump.rs and vocab.rs import nothing from datagram; a wait asked through `Io::r#yield` is answered from unread bytes as `Io::wait`'s is
- [ ] Revisit NET_WAIT_HANDLES (4, owner ruling 2026-12-04, to be seen with use): raising it, or inline storage spilling to a Vec, changes no signature since NetHandles' fields are private; replace the panicking push with a const-checked `from<const M: usize>([Handle; M])` (compile error past the limit, inline const, Rust 1.79) and `try_push` returning a hand-written NetHandlesFull error, so a mux merging children's waits reports the overflow instead of panicking.
- [x] A forwarded datagram moves up whole or fails the inner wait with `BufferFull`, never cut
- [x] IMAP port: the `Forward` impls of its three requests moved from the test script into the library
- [ ] The mux brick: the simulator sweep across shapes with its mutation test, IDLE children, interruption reaching every child, Miri; document that a datagram with no waiting taker is dropped
- [ ] The simulator as the push test harness, driving coroutines directly (no sansio bridge, owner ruling 2026-12-04)
- [x] Docs: a Push protocols section in the src/lib.rs header, spec folds, CHANGELOG
- [ ] Log and archive, once the owner has reviewed

## Differences from the study's prototype

- `NetWake::now` is an `Option<Duration>`: a wake the pump answers from unread bytes has no host clock to give, and a stale or zero clock would arm deadlines in the past.
- No dedicated leaf future and no new driver state for a wait: the pump looks at `Vocab::unread_handles` before handing a request over, and the generic `Yielding` leaf builds the reply with `Request::wake` when the pump lends unread bytes. The wake path sits in a cold function, so every other request's leaf keeps the code of a host's answer alone; a pull vocabulary's pump folds the check away. `Io::wait` stays as a typed convenience over `Yielding`, as `Io::read` is.
- The default `Request::wake` panics: the pump calls it only for a handle `unread_handles` gave, which is empty by default, so it is reached only by a request overriding `unread_handles` alone. An `Option`-returning hook would only move that panic into the driver and make `NetWait` wrap its reply.
- Leaves put their request in the slot through one helper matching an empty slot, so the slot's drop glue no longer runs per request: a pull echo costs about 800 instructions per round against 832 before the change.
