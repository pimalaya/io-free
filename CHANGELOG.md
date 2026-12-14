# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Added the `Request`, `Vocab` and `Yields` traits and the `vocab!` macro.

  An application declares the requests its host answers in one vocabulary, shared by the coroutines of every protocol it speaks.

- Added the `capability!` macro.
- Added `buffer::Handle`, a stream the host minted, and `buffer::ReadView`, the host's unread bytes for it.

  Requests own their data, so a host may keep them; replies borrow the host's buffers through a `ReadView`, whose `data` advances as `consume` takes bytes.

- Added `Io::peek`, which lends the unread bytes of a stream without reading any; the pump answers it, unseen by the host.

  A peek-or-read (`PeekOrRead`, over a `Lend` request, `CoroutineState::PeekingOr`) peeks or reads in one request: the pump lends the unread bytes when there are some or the stream ended, and hands the read to the host otherwise, so an empty buffer costs no extra resume.

- Added the `Io` vocabulary token.
- Added the `Driver`.

  It runs any future over a vocabulary as a classic coroutine, with no runtime and no allocation. Misuse reachable from safe code panics and never corrupts memory, a request polled through another vocabulary included, whatever the alignment of its replies.

- Added the `Pump`, whose `resume` returns each request with the `Answer` that answers it, once.
- Added the `ReadBuffer` and `ReadBuffers` host buffers.

  Each grows up to a limit the host sets, its capacity never past it, then refuses with `ReadBufferFull`, and shrinks back to its initial capacity once its unread bytes fit in half of it or its stream is removed.

- Added the `ReadBufferNone` host buffers, for a pump whose vocabulary has no read request.

  It allocates nothing: a peek through it sees no byte, and a read asked over it fails with `ReadBufferFull(0)`.

- Added the `Forward`, `Forwards` and `Relay` traits, `forward::owned` and the generated `forward` method, for layers.

  A forward is one async method that may ask several requests below. A domain crate writes the forward of each of its requests (io-net's forwarded read takes the bytes already unread below first). `forward` takes the answer of any vocabulary yielding its requests, so a group's sum forwards from a vocabulary embedding it, and `Relay` lets a layer forwarding everything be written once for any vocabulary. `forward::owned` is the whole forward of a request whose reply owns its data.

  `forward` cannot fail: errors from below go up as they are. `forward::copy` moves the bytes a forwarded read takes below into the layer's buffer, which therefore lives as long as the stream, lent to each of the layer's pumps, and fails when not a byte fits.

  A layer takes its inner coroutine pinned by its caller (`Pin<&mut F>`): taken by value, it is stored twice and each level doubles the future below.

- Added the pump answering a wait itself when one of its handles holds unread bytes, as a peek-or-read peeks first: the host never sees it, and the wake carries no clock. A request opts in through two hooks with neutral defaults, `Request::unread_handles` and `Request::wake`, which io-net's `NetWait` implements: the pump and the driver name no request kind, a wait yielded through `Io::r#yield` is answered alike, and `vocab!` delegates to them (`Vocab::unread_handles`) at no cost for a vocabulary keeping the defaults.
- Added `Pump::answer`: a host keeps a request and answers it later, after resuming other pumps, still once.
- Added the out-of-step marks of `HostBuffers` (`out_of_step`, `mark_out_of_step`), one per stream: a pump dropped once resumed and before its coroutine completed marks every open stream its run touched, so a run dropped mid-command (an async host's timeout or `select`, a blocking host returning early, a panic) is told by every host, with no guard to hold. `Pump` implements `Drop` for it: its borrow of the buffers lasts until it goes out of scope.

  A request on a stream out of step is refused, unseen by the host, with its own failure built from `Refused::OutOfStep` (`Request::refuse`), and a peek on it is lent no byte, instead of reading the reply of the dropped command as its own; requests on other streams, opens and closes go through. A request names the streams it touches, the one it closes and its refusal (`Request::handles`, `closes`, `refuse`). Closing the stream clears its mark: the pump forgets the stream's buffer and mark as it hands the close out. A run tracks at most `RUN_STREAMS` open streams without allocating, refusing one more with `Refused::TooManyStreams` until it closes one. A pump nested in a live pump's answer over the same buffers runs as usual. `HostBuffers` implementations gain the two methods.

- Added the application catalogue: `app!` declares an application's modules, one `field: path;` line each, and generates `App` with `App::new(&config)`, the vocabulary `AppVocab` and its sums, and `Run`; `app_async!` takes the same lines and generates `RunAsync`.

  A module is plain Rust: it implements `Module` (what it serves, the view it is built from) and `Serve` or `ServeAsync`, and its Rust module exports `Module<'a>` and `Slot` aliases. Each request names its slot (`Route`, the slot a marker of the crate defining the request), and a request is a vocabulary of its own, so the catalogue is flat: any request, a module's own coroutine's included, reaches the module of its slot. A module may answer through a coroutine of its own (`Serve::front`), nested on the same `App` over the lent read buffers, with no allocation when blocking and one box per run when asynchronous. `App::new` takes each view from the configuration, a missing one failing to compile: `Arc<View>` cloned from `AsRef<Arc<View>>`, `&View` from `AsRef<View>`, `()` from anything; the configuration's borrow is decoupled from the modules' lifetime, so an `App<'static>` of modules owning their views is built from a configuration living less. `App::buffers` is public, sized from `app::READ_CAPACITY` and `app::READ_LIMIT` until the application replaces it. `vocab!` stays for a domain crate's groups, layers and tests.

- Added `#[cfg(..)]` lines to `app!` and `app_async!`, so an application declares one catalogue whose modules follow its features.

  A line gated out adds no variant, field, slot or bound to the catalogue, and its path is never read, so it may name a crate the build leaves out. A gated line's path is read from a child module glob-importing the invoking one: a `crate::` path, an extern crate or a name of the invoking module resolves there, a `self::` or `super::` path or a module local to a function body does not. Lines without a cfg resolve as before.

- Added `App::with_buffers`, generated by `app!` and `app_async!`: an `AppWithBuffers` runs the `App`'s modules over read buffers the caller keeps, implementing `Run` or `RunAsync`, so library commands run on it unchanged.

  It serves a session whose streams outlive its `App`, as in a binding whose transport is lent for one native call: the session keeps its buffers and runs each call's `App` over them. Unread bytes cross from one call's `App` to the next, and a run cut off (a panic, a dropped future) marks the session's buffers in place, where buffers moved into the `App` and back lost the mark with the `App`. The `App`'s own buffers are untouched by such a run.

- Added `Run` and `RunAsync`, which run a coroutine built from an `Io` to completion on a catalogue, and `run_traits!`, which generates a library's two extension traits over them from one list of commands, so a library ships commands instead of a client.

- Added `Yields::take`, generated by `vocab!` for every entry, a group's included: a layer picks out the requests it answers itself.
- Added unsized futures to `Driver` and `Pump`, so a pump runs a `dyn Future`.
- Added the hooks through which a request crate plugs into the core: `Fallible` (a reply built from the request's error, which `Answer::fail` takes), `Lend` (a read answered by lending a stream's bytes, which `Answer::lend` records and `PeekOrRead` folds into a peek), and `Refused` (why a pump refuses a request unseen by the host: out of step, or past `RUN_STREAMS`), which `Request::refuse` turns into the request's own failure.
- Added `Answer::viewed`, `Viewed` and `ViewedOutput` to the public API, for a request answered from a buffer's view with what the host recorded beside it (io-net's wait), `HostBuffers::drain`, and `forward::copy`, the core of a forwarded read.

### Changed

- Raised the minimum Rust version to 1.87, for precise capturing (`use<..>`) in the return type of `Serve::front`.

- **BREAKING**: The core names no request. The network, filesystem, time, environment, program, random and notification requests move to crates of their own (`io-net`, `io-fs`, `io-time`, `io-env`, `io-process`, `io-random`, `io-notify`), with their `Io` methods as extension traits (io-net's `NetAsk`), their slots (`NetSlot`) and their groups. Paths `io_free::net::*` become `io_net::*`; `Handle` and `ReadView` stay here, in `io_free::buffer`; `io::WRITE_CHUNK` becomes io-net's `NET_WRITE_CHUNK`; `io_free::slot` keeps `Route` alone. A group macro answers `(@embed $io, ...)` and calls `$io::vocab!`.

- **BREAKING**: `App::close` is gone: an application closes a stream by running its close (`app.run(|io| io.close(handle))`), and the pump forgets the stream's buffer and out-of-step mark as it hands the close out, whatever the host answers, at every level of layers.

- A consume no longer calls into the buffer's shrinking unless the buffer grew: the check is inline, the shrink out of line.

- Errors are written by hand, with their own `Display` and `Error` impls: the crate no longer depends on thiserror, and has no dependency left.

  Each message describes its own level only, never the message of the error it wraps, which `source()` returns: walk `source()` to print the whole chain.

- Renamed the request words after std's coroutines: `Request::Ask` is `Request::Params`, `Request::Reply` and `Vocab::Reply` are `Output`, `Io::ask` is `Io::r#yield` and its future `Yielding`.

  A vocabulary's sums read `AppYield` and `AppOutput`; `Answer` keeps its name and answers through `reply`. A group macro's `@reply` arm is `@output`, which a hand-written group renames.

- `Pump::resume` returns a `PumpState`, `Yielded { request, answer }` or `Complete(output)`, in place of an optional tuple then `Pump::output`, which is gone: the output exists only once the coroutine completed, and resuming it again panics.
