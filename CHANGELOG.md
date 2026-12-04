# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Added the `Request`, `Vocab` and `Yields` traits and the `vocab!` macro.

  An application declares the requests its host answers in one vocabulary, shared by the coroutines of every protocol it speaks.

- Added the `capability!` macro.
- Added the network requests (`NetRead`, `NetWrite`, `NetConnect`, `NetTlsUpgrade`, `NetClose`) and the `net_group!` macro.

  Requests own their data, so a host may keep them; replies borrow the host's buffers through a `ReadView`, whose `data` advances as `consume` takes bytes.

- Added `NetError`, the failure of a network request.

  Every network reply is a `Result`: the host answers a failure, a timeout or an interruption to the coroutine with `Answer::fail` instead of dropping it, and its own error travels whole as the error's source. An interruption stops the coroutine at once; whether its stream stays usable is the protocol's to say.

- Added `Io::read_timeout`, a read with a timeout, and `Io::read_until`, which reads until a closure completes and fails at the end of the stream.
- Added `Io::peek`, which lends the unread bytes of a stream without reading any; the pump answers it, unseen by the host, and `Io::read_until` peeks first.
- Added the time requests (`TimeNow`, `TimeSleep`), so coroutines need no clock of their own.
- Added `WRITE_CHUNK`, the most bytes one write request carries.
- Added the `ProcessExec` request.
- Added the `Io` vocabulary token.
- Added the `Driver`.

  It runs any future over a vocabulary as a classic coroutine, with no runtime and no allocation. Misuse reachable from safe code panics and never corrupts memory, a request polled through another vocabulary included, whatever the alignment of its replies.

- Added the `Pump`, whose `resume` returns each request with the `Answer` that answers it, once.
- Added the `ReadBuffer` and `ReadBuffers` host buffers.

  Each grows up to a limit the host sets, then refuses with `ReadBufferFull`.

- Added the `Forward` and `Forwards` traits and the generated `forward` method, for layers.

  `forward` cannot fail: errors from below go up as they are, and a full layer buffer fails the inner read.
