---
cairn: change
id: fallible-requests
status: landed
created: 2026-12-03
---

# Fallible requests

A network reply cannot fail today: a read answers a view, a write, an upgrade and a close answer `()`, a connect answers a handle. When an I/O fails, the host's only way out is to drop the pump, which destroys the coroutine. Every host thus carries two levels of error (`run(…)??`), host errors leak into library errors (io-smtp's `SmtpClientError::Io`, `ReadBufferFull`, `Tls`), and a pending read can neither be interrupted nor time out, while IMAP IDLE must send `DONE` on cancellation or every 29 minutes.

Network replies become `Result`s over a `NetError`: `TimedOut`, `Interrupted`, `BufferFull`, `Eof` (raised by `Io::read_until` only, the end of a stream staying `ReadView::eof` for a plain read) and `Failed`, the host's own error behind an `Arc<dyn Error + Send + Sync>`, so its whole source chain and its concrete type (by downcast) survive, and the error stays `Clone`. A read carries an optional timeout (`Io::read_timeout`). The host answers a failure with `fail`, or still drops the pump on a fatal one. An interrupted read consumed nothing, so the coroutine may go on with its protocol; an interrupted write leaves its stream in an unknown state.

Time moves to the host: a `time` module with `TimeNow` (a monotonic duration since an origin of the host's) and `TimeSleep` (interruptible), so coroutines stay `no_std`, with no `Instant` nor `AtomicBool`.

Layers get simpler: `forward` hands errors up as they are, and answers `BufferFull` to its inner read when its own buffer is full, so `forward` cannot fail any more. Two review findings in the same code are fixed on the way: a forwarded `NetClose` now forgets the layer's buffer for that stream, and `ReadView::consume` saturates instead of overflowing.

`ProcessExec` stays as is: `ProcessOutput` already carries its failures. Every host breaks, replies changing type, which 0.x allows. Consumers move: io-smtp, its examples, send-backends and its fuzz targets.
