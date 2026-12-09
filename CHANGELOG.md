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

  A connection names its network profile: `NetConnect` asks a `NetConnectTo`, its endpoint and a `NetProfile` (`Io::connect(endpoint, profile)`), a number the application gives a set of TLS settings, so one host serving several backends opens each stream, and upgrades it, with the settings of its own. A proxy is no profile setting: a net module's coroutine decides it.

- Added `NetError`, the failure of a network request.

  Every network reply is a `Result`: the host answers a failure, a timeout or an interruption to the coroutine with `Answer::fail` instead of dropping it, and its own error travels whole as the error's source. An interruption stops the coroutine at once; whether its stream stays usable is the protocol's to say. The enum is `#[non_exhaustive]`: match it with a wildcard arm.

- Added `Io::read_timeout`, a read with a timeout, and `Io::read_until`, which reads until a closure completes and fails at the end of the stream.

  A zero timeout reads only what is already there on the stream: the host answers `TimedOut` at once when nothing came, arming no timer, so a coroutine checks a connection at no cost. Bytes an earlier read left unread in the buffer do not count: a coroutine peeks first.

- Added `Io::peek`, which lends the unread bytes of a stream without reading any; the pump answers it, unseen by the host.

  `Io::read_until` peeks or reads in one request (`CoroutineState::PeekingOr`): the pump lends the unread bytes when there are some or the stream ended, and hands the read to the host otherwise, so an empty buffer costs no extra resume.

- Added `TlsUpgradeUnread`: `Io::tls_upgrade` refuses an upgrade while the stream holds unread bytes, before the host sees it, so plaintext sent before the upgrade is never read as if it came over TLS (the CVE-2011-0411 class).
- Added the time requests (`TimeNow`, `TimeSleep`), so coroutines need no clock of their own.
- Added the `RandomBytes` request, `Io::random_bytes` and the `RandomIo` capability, so coroutines need no source of randomness of their own.

  The host replies with exactly the number of bytes asked, drawn from a cryptographically secure source, or with a `RandomError`: `Unavailable` without such a source, `Failed` keeping its own error whole. `Io::random_bytes` fails with `Length` when the host gave another number of bytes.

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

- Added the `ReadBufferNone` host buffers, for a pump whose vocabulary has no read request.

  It allocates nothing: a peek through it sees no byte, and a read asked over it fails with `ReadBufferFull(0)`.

- Added the `Forward`, `Forwards` and `Relay` traits, `forward::owned` and the generated `forward` method, for layers.

  A forward is one async method that may ask several requests below. A forwarded read takes the bytes already unread below before asking the host for more, and copies as many as the layer's buffer grows to hold; a forwarded TLS upgrade is refused while bytes wait below. `forward` takes the answer of any vocabulary yielding its requests, so a group's sum forwards from a vocabulary embedding it, and `Relay` lets a layer forwarding everything be written once for any vocabulary. `forward::owned` is the whole forward of a request whose reply owns its data.

  `forward` cannot fail: errors from below go up as they are, and a full layer buffer fails the inner read. A forwarded read moves the bytes it takes below into the layer's buffer, which therefore lives as long as the stream, lent to each of the layer's pumps.

  A layer takes its inner coroutine pinned by its caller (`Pin<&mut F>`): taken by value, it is stored twice and each level doubles the future below.

- Added the datagram requests (`NetBind`, `NetSendTo`, `NetWait`) and `DatagramIo`, for protocols driven by events.

  `Io::wait` ends at the first of a datagram or a stream's bytes on up to `NET_WAIT_HANDLES` handles, a deadline on the host's clock, or a notification, which is no interruption; each wake the host answers carries its clock, so a coroutine keeps its timers as values and asks the wait again after every wake. A datagram reaches the coroutine whole and alone (`Answer::received`), a stream's bytes stay until consumed (`Answer::streamed`), and a `NetFilter` tells apart the datagrams of sub-protocols sharing a socket. `NetSendTo` hands its buffer back, so sending allocates nothing per datagram. A layer forwards a wait, moving a datagram up whole or failing the inner wait with `BufferFull`.

- Added the pump answering a wait itself when one of its handles holds unread bytes, as `Io::read_until` peeks first: the host never sees it, and the wake carries no clock. A request opts in through two hooks with neutral defaults, `Request::unread_handles` and `Request::wake`, which `NetWait` implements: the pump and the driver name no request kind, a wait yielded through `Io::r#yield` is answered alike, and `vocab!` delegates to them (`Vocab::unread_handles`) at no cost for a vocabulary keeping the defaults.
- Added `Pump::answer`: a host keeps a request and answers it later, after resuming other pumps, still once.
- Added the out-of-step marks of `HostBuffers` (`out_of_step`, `mark_out_of_step`), one per stream: a pump dropped once resumed and before its coroutine completed marks every open stream its run touched, so a run dropped mid-command (an async host's timeout or `select`, a blocking host returning early, a panic) is told by every host, with no guard to hold. `Pump` implements `Drop` for it: its borrow of the buffers lasts until it goes out of scope.

  A request on a stream out of step fails, unseen by the host, with `NetError::Failed` whose source is `NetOutOfStep`, and a peek on it is lent no byte, instead of reading the reply of the dropped command as its own; requests on other streams, connects and closes go through. A request names the streams it touches, the one it closes and its refusal (`Request::handles`, `closes`, `refuse`). Closing the stream, its buffer removed (`HostBuffers::remove`), clears its mark. A run tracks at most `RUN_STREAMS` open streams without allocating, refusing one more with `NetTooManyStreams` until it closes one. A pump nested in a live pump's answer over the same buffers runs as usual. `HostBuffers` implementations gain the two methods.

- Added the application catalogue: `app!` declares an application's modules, one `field: path;` line each, and generates `App` with `App::new(&config)`, the vocabulary `AppVocab` and its sums, and `Run`; `app_async!` takes the same lines and generates `RunAsync`.

  A module is plain Rust: it implements `Module` (what it serves, the view it is built from) and `Serve` or `ServeAsync`, and its Rust module exports `Module<'a>` and `Slot` aliases. Each request names its slot (`Route`; io-free's in `slot`), and a request is a vocabulary of its own, so the catalogue is flat: any request, a module's own coroutine's included, reaches the module of its slot. A module may answer through a coroutine of its own (`Serve::front`), nested on the same `App` over the lent read buffers, with no allocation when blocking and one box per run when asynchronous. `App::new` takes each view from the configuration, a missing one failing to compile: `Arc<View>` cloned from `AsRef<Arc<View>>`, `&View` from `AsRef<View>`, `()` from anything; the configuration's borrow is decoupled from the modules' lifetime, so an `App<'static>` of modules owning their views is built from a configuration living less. `App::buffers` is public, sized from `app::READ_CAPACITY` and `app::READ_LIMIT` until the application replaces it. `App::close` closes a stream and clears its out-of-step mark. `vocab!` stays for io-free's groups, layers and tests.

- Added `Run` and `RunAsync`, which run a coroutine built from an `Io` to completion on a catalogue, and `run_traits!`, which generates a library's two extension traits over them from one list of commands, so a library ships commands instead of a client.
- Added `NetOpen`, `Io::open` and `NetOpenIo`: a stream to the endpoint itself, which a net module's coroutine asks once it decided a `NetConnect`'s route. It joins the `Net` group.
- Added the `EnvGet` request and `Io::env_get`, an environment variable of the host, `Ok(None)` when unset, `Err(EnvGetError::NotUnicode)` when its value is not valid Unicode.
- Added the `NotifySend` request and `Io::notify_send(params)`, a desktop notification of a summary, a body and an optional freedesktop sound name (`NotifySendParams::sound_name`), failing with a `NotifySendError` (`Unavailable` with no notification service) without ending the coroutine.
- Added `fs::path::FsPath`, a path as the host's platform spells it (bytes on Unix, WTF-8 on Windows), converting from a `String` as is: `FsFileRead` and `FsPathMeta` take one (`Io::file_read` and `Io::path_meta` take `impl Into<FsPath>`), so a path given by the user that is not UTF-8 reaches its file.
- Added the `Time` group, so one module serves the clock.

- Added `NetTlsAccept` and `Io::tls_accept`, the server side of a TLS handshake: the coroutine names the stream and the ALPN protocols it accepts, the host handshakes with its own server settings. Refused while the stream holds unread bytes, as an upgrade is, so commands a client pipelined past STARTTLS are never read as if they came over TLS. It belongs to the `Net` group, served by the module owning the stream, and stays out of `NetIo`, which bounds clients.

- Added `Yields::take`, generated by `vocab!` for every entry, a group's included: a layer picks out the requests it answers itself.
- Added unsized futures to `Driver` and `Pump`, so a pump runs a `dyn Future`.
- Added the filesystem requests, `FsIo` and the `fs_group!` macro, shared by every filesystem crate (Maildir, vdir, mbox), one path per request.

  Whole files read and written (`FsFileWriteMode::Create`, `CreateNew` or `Truncate`, optionally private to their owner), ranges read and written at an offset, files truncated, removed, copied (a copy onto the file itself refused) and synced, directories read (a name that is not valid UTF-8 given lossily, which may name another file), created with their parents, removed (empty or recursively) and synced, paths renamed, their metadata read (kind, length, modification time, inode) and canonicalized. A path is a `/`-separated `String`. Every reply is a `Result` over `FsError` (`NotFound`, a file where a directory is expected included, `AlreadyExists`, `PermissionDenied`, `Replaced` when the path no longer leads to the file the host holds open at it, `Interrupted`, `Failed` keeping the host's error whole), a `#[non_exhaustive]` enum, and `FsFallible` fails any of them generically. Each request has a method on `Io` (`file_read`, `dir_read`, `path_meta` and the others) and a `Forward` impl, so the group forwards from any vocabulary embedding it. Locks, the clock, randomness and the process identity are no filesystem requests.

### Changed

- Raised the minimum Rust version to 1.87, for precise capturing (`use<..>`) in the return type of `Serve::front`.

- **BREAKING**: One net slot, one net group. The `Net` group holds every network request: `NetTlsAccept`, `NetBind`, `NetSendTo` and `NetWait` join `NetRead`, `NetWrite`, `NetConnect`, `NetOpen`, `NetTlsUpgrade` and `NetClose`, all routed to `slot::Net`, so one module owns streams and datagram sockets in one handle table and `NetClose` closes either kind. The `Datagram` group (`Datagram`, `DatagramYield`, `DatagramOutput`), the `datagram_group!` macro and `slot::Datagram` are gone. A vocabulary embedding both groups keeps `Net(group io_free::net_group)` only, one listing `NetTlsAccept` beside the `Net` group drops that entry, and a host matching `NetYield` answers the new variants (`TlsAccept`, `Bind`, `SendTo`, `Wait`) or refuses them with a wildcard arm. Coroutine bounds (`NetIo`, `DatagramIo`, `Yields<Q>`) are unchanged.

- **BREAKING**: The network requests ask named structs instead of tuples, as the filesystem ones do: `NetReadParams { handle, timeout }`, `NetWriteParams { handle, bytes }`, `NetTlsUpgradeParams { handle, host, alpn }`, `NetTlsAcceptParams { handle, alpn }` and `NetSendToParams { handle, peer, datagram }`. `NetBind` replies a `NetBindData { handle, local }`, which `Io::bind` gives. A host reads `params.handle` where it matched `AppYield::Read((handle, _))`; the other `Io` methods keep their signatures.

- **BREAKING**: Moved the requests into modules by concern, the path naming the domain then the target. Every `Io` method now lives beside its requests, with no change to its name or signature. A consumer updates its imports:

  - `net::{NetEndpoint, NetProfile, NetConnectTo, NetConnect}` to `net::connect::*`
  - `net::{NetTlsUpgrade, NetTlsAccept, TlsUpgradeUnread}` to `net::tls::*`
  - `datagram::{NET_WAIT_HANDLES, NetHandles, NetWaitFor, NetWoken, NetWake, NetWait}` to `net::wait::*`
  - `datagram::{NET_FILTER_BYTES, NetFilter, NetBind, NetSendTo, DatagramIo}` to `net::datagram::*`; the `datagram` module is gone
  - `fs::{FsFileWriteMode, FsFileWriteParams, FsFileReadRangeParams, FsFileWriteRangeParams, FsFileTruncateParams, FsFileRead, FsFileWrite, FsFileReadRange, FsFileWriteRange, FsFileTruncate, FsFileRemove, FsFileCopy, FsFileSync}` to `fs::file::*`
  - `fs::{FsDirEntry, FsDirRemoveParams, FsDirRead, FsDirCreate, FsDirRemove, FsDirSync}` to `fs::dir::*`
  - `fs::{FsKind, FsMeta, FsPathPair, FsPathRename, FsPathMeta, FsPathCanonicalize}` to `fs::path::*`

  `net` keeps `Handle`, `NetError`, `NetFallible`, `NetOutOfStep`, `ReadView`, `NetRead`, `NetWrite`, `NetClose`, `NetIo` and the `Net` group; `fs` keeps `FsError`, `FsFallible`, `FsIo` and the `Fs` group. The `net_group!` and `fs_group!` macros keep their names and emit the new paths.

- Errors are written by hand, with their own `Display` and `Error` impls: the crate no longer depends on thiserror, and has no dependency left.

  Each message describes its own level only, never the message of the error it wraps, which `source()` returns: walk `source()` to print the whole chain.

- Renamed the request words after std's coroutines: `Request::Ask` is `Request::Params`, `Request::Reply` and `Vocab::Reply` are `Output`, `Io::ask` is `Io::r#yield` and its future `Yielding`.

  A vocabulary's sums read `AppYield` and `AppOutput`; `Answer` keeps its name and answers through `reply`. The groups follow: `NetReply` is `NetOutput`, and a group macro's `@reply` arm is `@output`, which a hand-written group renames.

- `Pump::resume` returns a `PumpState`, `Yielded { request, answer }` or `Complete(output)`, in place of an optional tuple then `Pump::output`, which is gone: the output exists only once the coroutine completed, and resuming it again panics.
