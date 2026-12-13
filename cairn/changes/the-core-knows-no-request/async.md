---
cairn: change
id: the-core-knows-no-request
part: async
---

# Later: the tokio and smol hosts

Planned on 2026-12-13 at the owner's request, not part of this change's wave: it becomes a change of its own when a consumer asks. Himalaya runs blocking and needs none of it.

## Crates

Each builds on its domain's `-std` crate, which holds what every host of the domain shares:

| Domain | tokio | smol |
| --- | --- | --- |
| net | io-net-tokio: tokio sockets, tokio-rustls | io-net-smol: async-net sockets, futures-rustls |
| time | io-time-tokio: tokio's timers | io-time-smol: async-io's `Timer` |
| fs | io-fs-tokio: `FsHostStd` on `spawn_blocking` | io-fs-smol: `FsHostStd` on `blocking::unblock` |
| process | io-process-tokio: the same | io-process-smol: the same |

env (io-env-std), random (io-random-std) and notify (io-notify-zbus) serve `ServeAsync` from their existing crates; io-notify-dbus and io-notify-rust answer on the caller's blocking pool. smol is taken as its component crates (async-io, async-net, blocking, futures-lite, futures-rustls), so any executor drives the hosts. io-free changes nothing: `ServeAsync`, `RunAsync` and `app_async!` hold, one `Box::pin` per front run (ruled 2026-12-09).

## Proposed decisions

1. TLS through rustls only at first (`rustls-ring` or `rustls-aws` on the async net hosts); native-tls on an async runtime when someone asks. TLS as a coroutine stays out: native-tls and the platform verifier are no coroutines.
2. One clock per process: `TimeNow` answers the time since one `Instant` per process, held by io-time-std and read by every time and net host of every runtime, since a `NetWait` deadline is on `TimeNow`'s clock. `TimeHostStd` moves to it too.
3. The async net hosts answer `NetWait`, which `NetHostStd` refuses: up to `NET_WAIT_HANDLES` handles, the deadline on the shared clock, the filter applied to datagrams, and `Notified` raised through a notifier the host hands the application (cloneable and `Send`).
4. Dropping a run's future cancels it and marks its streams out of step; a stop that keeps its stream (an IMAP IDLE left on purpose) is an interruption signal the application gives each async net and time host, answering the pending read, wait or sleep `Interrupted`.
5. fs and process keep one semantics: the std host on the blocking pool, its state behind an `Arc<Mutex<_>>`, so a cancelled run loses no held file.
6. Unix sockets on Windows: tokio and async-net have none, so `NetEndpoint::Unix` fails there as unsupported.
7. One conformance suite, written once as async scenarios over `RunAsync`, run under tokio and smol, the std suite mirroring it by name, runs dropped at each await.

## Order

tokio first, then smol (the second proves the shapes hold no tokio assumption), then the first async consumer, reviewed on its own. Out: `RunLocal` (ruled out 2026-12-09), an executor of our own.

## Risks

Every async answer must be cancellation-safe: a future dropped mid-request leaves no half-recorded handle. The conformance suite is the guard.
