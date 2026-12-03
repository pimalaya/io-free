---
cairn: log
change: fallible-requests
landed: 2026-12-03
---

# Fallible requests

A network reply could not fail, so a host met with an I/O error could only drop the pump, destroying the coroutine: every host carried two levels of error, host errors leaked into library errors, and a pending read could neither time out nor be interrupted, which IMAP IDLE needs.

Network replies are now `Result`s over `NetError` (`TimedOut`, `Interrupted`, `BufferFull`, `Eof`, `Failed`). `Failed` holds the host's own error behind an `Arc<dyn Error + Send + Sync>`, its source being that error itself, so its chain and its concrete type survive (a `std::io::Error` downcasts back) and the error stays `Clone`. The host answers a failure with `Answer::fail` or `Pump::fail`, for any `NetFallible` request. `NetRead` asks an optional timeout (`Io::read_timeout`), and `Io::read_until` loops reads until a closure completes, failing with `Eof` when the stream ends first; a plain read still sees the end of a stream through `ReadView::eof`. The `time` module adds `TimeNow` and `TimeSleep` (interruptible, `TimeInterrupted`), so coroutines need no clock.

`forward` cannot fail any more: errors from below go up as they are, and a full layer buffer answers `BufferFull` to the inner read, the bytes below staying unread. Two review findings in the same code were fixed: a forwarded `NetClose` now forgets the layer's buffer, and `ReadView::consume` saturates instead of overflowing.

Every `Io` network method returns a `Result`, and the closure type of the methods handing their reply over as is is named `AsIs`. io-smtp, its examples, send-backends and its fuzz targets moved: SMTP errors gained a `Net` variant, the std and tokio hosts answer their I/O failures to the coroutine, and `SmtpClientError` lost its `Io`, `ReadBufferFull` and `Tls` variants.

The tests pass natively; the Miri run of the whole suite is pending. Tarpaulin's llvm engine reports seven lines of `Pump::step` as uncovered, though every test runs them; the commit before this change reports the same lines.

Capabilities moved: requests (new: network failures, time), vocabulary (layers forward errors, never fail).
