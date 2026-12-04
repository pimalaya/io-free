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

  A TLS session names its target and its ALPN protocols: `NetTlsUpgrade` asks the stream, the certificate name and the protocols (`Io::tls_upgrade(handle, host, alpn)`), and `NetEndpoint::Tls` carries `alpn`, so a layer tunnelling through a proxy names its target and one host shared by several protocols offers each session its own.

- Added `NetError`, the failure of a network request.

  Every network reply is a `Result`: the host answers a failure, a timeout or an interruption to the coroutine with `Answer::fail` instead of dropping it, and its own error travels whole as the error's source. An interruption stops the coroutine at once; whether its stream stays usable is the protocol's to say.

- Added `Io::read_timeout`, a read with a timeout, and `Io::read_until`, which reads until a closure completes and fails at the end of the stream.
- Added `Io::peek`, which lends the unread bytes of a stream without reading any; the pump answers it, unseen by the host.

  `Io::read_until` peeks or reads in one request (`CoroutineState::PeekingOr`): the pump lends the unread bytes when there are some or the stream ended, and hands the read to the host otherwise, so an empty buffer costs no extra resume.

- Added `TlsUpgradeUnread`: `Io::tls_upgrade` refuses an upgrade while the stream holds unread bytes, before the host sees it, so plaintext sent before the upgrade is never read as if it came over TLS (the CVE-2011-0411 class).
- Added the time requests (`TimeNow`, `TimeSleep`), so coroutines need no clock of their own.
- Added `WRITE_CHUNK`, the most bytes one write request carries.

  `Io::write` copies its pieces into chunks of at most that size, each allocated once at its final size.

- Added `Io::write_owned`, which hands a buffer of at most `WRITE_CHUNK` bytes to the host as is, without the copy `Io::write` makes.

  A command built in a `Vec` reaches the host without a second allocation and a second copy, credentials included.

- Added the `ProcessExec` request.
- Added the `Io` vocabulary token.
- Added the `Driver`.

  It runs any future over a vocabulary as a classic coroutine, with no runtime and no allocation. Misuse reachable from safe code panics and never corrupts memory, a request polled through another vocabulary included, whatever the alignment of its replies.

- Added the `Pump`, whose `resume` returns each request with the `Answer` that answers it, once.
- Added the `ReadBuffer` and `ReadBuffers` host buffers.

  Each grows up to a limit the host sets, its capacity never past it, then refuses with `ReadBufferFull`, and shrinks back to its initial capacity once its unread bytes fit in half of it or its stream is removed.

- Added the `Forward`, `Forwards` and `Relay` traits, `forward::owned` and the generated `forward` method, for layers.

  A forward is one async method that may ask several requests below. A forwarded read takes the bytes already unread below before asking the host for more, and copies as many as the layer's buffer grows to hold; a forwarded TLS upgrade is refused while bytes wait below. `forward` takes the answer of any vocabulary yielding its requests, so a group's sum forwards from a vocabulary embedding it, and `Relay` lets a layer forwarding everything be written once for any vocabulary. `forward::owned` is the whole forward of a request whose reply owns its data.

  `forward` cannot fail: errors from below go up as they are, and a full layer buffer fails the inner read. A forwarded read moves the bytes it takes below into the layer's buffer, which therefore lives as long as the stream, lent to each of the layer's pumps.

  A layer takes its inner coroutine pinned by its caller (`Pin<&mut F>`): taken by value, it is stored twice and each level doubles the future below.

### Changed

- Errors are written by hand, with their own `Display` and `Error` impls: the crate no longer depends on thiserror, and has no dependency left.

  Each message describes its own level only, never the message of the error it wraps, which `source()` returns: walk `source()` to print the whole chain.
