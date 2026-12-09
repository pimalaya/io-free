---
cairn: delta
change: the-app-catalogue
---

## ADDED Requirements

### Requirement: An application declares its catalogue with app!

Capability: vocabulary. `app!` SHALL take one line per module, `field: path;`, each path naming a Rust module that exports `Module<'a>` and `Slot`, and SHALL generate `App<'a>` holding the modules (`App::modules`, an `AppModules`) and the read buffers, the vocabulary `AppVocab` with its sums `AppYield` and `AppOutput<'o>`, `App::new`, `App::close` and the implementation of `Run`. `app_async!` SHALL take the same lines and generate the same items, implementing `RunAsync` instead, `App::close` then being asynchronous: an application picks its runtime by the macro's name, since no macro can tell a module serving blocking from one serving asynchronously. The catalogue SHALL be flat: a request yielded by any coroutine run on the `App`, a module's own coroutine included, SHALL reach the module of its slot. A request no module serves SHALL fail to compile where a coroutine asking it is run; two modules in one slot SHALL fail to compile. The generated names being fixed, an application SHALL declare one catalogue per Rust module. A catalogue whose modules all borrow nothing SHALL still compile.

#### Scenario: A library coroutine run on the catalogue
- GIVEN an `App` whose catalogue holds a net module and an environment module
- WHEN the application runs a library's session on it
- THEN each network request reaches the net module, with no match written by the application

#### Scenario: A module overridden
- GIVEN two catalogues differing only by their environment module
- WHEN the same connect runs on each
- THEN each environment module answers in its slot, and the net module of each decides its route from that answer

### Requirement: A request names its slot

Capability: vocabulary. Each request SHALL name the slot of the catalogue serving it through `Route`, implemented by the crate defining the request. io-free SHALL route its own: `slot::Net` (the `Net` group, which SHALL hold every network request: `NetRead`, `NetWrite`, `NetConnect`, `NetOpen`, `NetTlsUpgrade`, `NetTlsAccept`, `NetClose`, `NetBind`, `NetSendTo` and `NetWait`), `slot::Fs`, `slot::Process`, `slot::Time` (the `Time` group), `slot::Random`, `slot::Env` and `slot::Notify`. Streams and datagram sockets SHALL share one slot, so one module holds every handle in one table and `NetClose` closes either kind. A request served alone MAY be its own slot. A request SHALL be the vocabulary of itself alone (`Vocab` and `Yields<Q>` for every `Q: Request`), so a module serving one request names it as its vocabulary.

#### Scenario: An application's own request
- GIVEN an application defining a request routed to itself as its slot
- WHEN a module serving it is named in the catalogue
- THEN a coroutine asking it reaches that module, with no `vocab!` written

#### Scenario: One table for streams and sockets
- GIVEN a catalogue whose only module serves the `Net` group
- WHEN a coroutine connects a stream, binds a socket, accepts TLS on the stream, waits on both and closes both
- THEN every request reaches that module, the socket numbered from the same table as the stream

### Requirement: A module serves what it declares

Capability: vocabulary. A module SHALL implement `Module<'a>`, naming what it serves (a request or a group) and its view, `&'a View` or `()`, and `Serve<Q, V>`, or `ServeAsync<Q, V>` under an asynchronous runtime, for what it serves, `V` being the application's vocabulary. The Rust module holding it SHALL export `pub type Module<'a>` and `pub type Slot`, the slot written only there; a module claiming the wrong slot SHALL fail to compile, its own requests then reaching no module. `ServeAsync::serve` SHALL be a plain `async fn`: only the catalogue calls it, on concrete types, which see its `Send`.

#### Scenario: One module for both runtimes
- GIVEN a module implementing `Serve` and `ServeAsync`
- WHEN a blocking catalogue and an asynchronous one both name it
- THEN each runs the same library commands through it

### Requirement: A module may serve through a coroutine

Capability: vocabulary. A module MAY answer a request through a coroutine of its own (`Serve::front`, `ServeAsync::front`, none by default), which borrows nothing of the module; the catalogue SHALL run it in a nested pump dispatched by the same `App`, over the read buffers lent by the outer answer, and SHALL answer the outer request with its output. Every request of a module with a front SHALL go through that front, at any depth: no mask tells a front's own requests apart. A front SHALL ask a lower request its module serves plainly (`NetOpen` for a `NetConnect`), never the one it fronts, which would nest it without end. A blocking nested run SHALL live on the stack and allocate nothing; an asynchronous one SHALL be boxed once per front run, the nested dispatch being a recursive future.

#### Scenario: A connection through a proxy
- GIVEN a net module whose front reads the environment and finds a proxy
- WHEN a library's session asks `NetConnect` to `example.org:143`
- THEN the front asks `EnvGet`, then `NetOpen` to the proxy, writes the tunnel request and reads its answer, and the session receives the handle

#### Scenario: A connection with no proxy
- GIVEN the same module with no proxy in the environment
- WHEN the session asks the same `NetConnect`
- THEN the host sees a single `NetOpen` to `example.org:143`

#### Scenario: Bytes past the proxy's answer
- GIVEN a proxy sending its answer and the server's greeting in one read
- WHEN the session reads the greeting
- THEN it gets it from the lent buffer, and the host receives no second read

### Requirement: The configuration is the only argument

Capability: vocabulary. `App::new` SHALL take the application's configuration only, each module's view taken from it through `FromConfig`: `()` from any configuration, `&'a View` where the configuration is `AsRef<View>`. A module needing settings SHALL get them from its view, never from a setter.

#### Scenario: A configuration missing a view
- GIVEN a catalogue whose module declares a view
- WHEN the application's configuration does not implement `AsRef` of that view
- THEN `App::new` fails to compile, naming the missing `AsRef`

### Requirement: The application sizes the read buffers

Capability: vocabulary. `App::new` SHALL build one read buffer per stream growing from `app::READ_CAPACITY` (4 KiB) to `app::READ_LIMIT` (1 MiB), and `App::buffers` SHALL be public, so an application whose protocols read larger replies replaces it before its first run.

#### Scenario: A limit too small
- GIVEN an application replacing the buffers with a limit of 8 bytes
- WHEN a session reads a longer greeting
- THEN the read fails with `NetError::BufferFull`

### Requirement: Applications run coroutines on their App

Capability: vocabulary. `Run::run` SHALL take a function building the coroutine from an `Io`, pump it to completion over the catalogue and return its output, through `Run::pump` over a `dyn Future`, so the loop compiles once per output type. `RunAsync::run` SHALL do the same as a future spelled `impl Future + Send`, the coroutine `Send`. An `App` SHALL be used from one thread at a time; a pool SHALL be several `App`.

#### Scenario: An asynchronous run
- GIVEN an `app_async!` catalogue whose modules answer after a pending poll
- WHEN a session connecting through a front runs on it
- THEN the run future is `Send`, and it completes as a blocking run would

### Requirement: A stream is closed on the App

Capability: vocabulary. `App::close` SHALL close a stream through the catalogue's `NetClose` and then forget its buffer, clearing its out-of-step mark even when the host failed to close it. It SHALL exist for a catalogue serving `NetClose` only.

#### Scenario: A stream back in step
- GIVEN a stream out of step after a run dropped mid-read
- WHEN the application calls `App::close` on it
- THEN the mark is gone, and a later run on that handle reaches the host

### Requirement: Libraries extend Run

Capability: vocabulary. `run_traits!` SHALL generate a library's two extension traits, over `Run` and `RunAsync`, from one list of commands, each implemented for every runner whose vocabulary has the library's capability trait, one method per command running the command's coroutine with `run`. A protocol library SHALL expose its commands to applications so, and SHALL NOT ship a client building its own host.

#### Scenario: A command called on the App
- GIVEN an application importing a library's `EchoRun`
- WHEN it calls `app.echo_say(handle, line)`
- THEN the command runs as `app.run` would run it, through the same modules

### Requirement: The environment is asked of the host

Capability: requests. `EnvGet` SHALL ask the value of one environment variable, answered `None` when unset or not valid Unicode, routed to `slot::Env`, asked with `Io::env_get`. It SHALL implement `Forward`, its reply going up as is.

#### Scenario: A proxy named by the environment
- GIVEN a net module's front deciding a connection's route
- WHEN it connects
- THEN it asks the proxy variable through `EnvGet` before opening any stream

### Requirement: Notifications are asked of the host

Capability: requests. `NotifySend` SHALL ask the host to show one notification, a summary and a body (`NotifySendParams`), routed to `slot::Notify`, asked with `Io::notify_send`. Its reply SHALL be a `Result` over `NotifySendError`: `Unavailable` when no notification service answers, `Failed` keeping the host's error whole as its source; the coroutine SHALL go on. It SHALL implement `Forward`, its reply going up as is.

#### Scenario: No notification service
- GIVEN a host with no notification service
- WHEN a coroutine asks `NotifySend`
- THEN it gets `NotifySendError::Unavailable` and goes on

### Requirement: A connection is opened as configured, a stream as asked

Capability: requests. `NetConnect` SHALL ask a connection to an endpoint as the application's configuration says, through a proxy or not: what libraries ask. `NetOpen` SHALL ask a stream to the endpoint itself, the pair of `NetClose`: what a net module's coroutine asks once it decided the route, served by a plain host. Both SHALL ask a `NetConnectTo` and SHALL never be refused. `NetOpen` SHALL join the `Net` group and route to `slot::Net`, asked with `Io::open`, implement `NetFallible` and `Forward`, and stay out of `NetIo`; `NetOpenIo` SHALL be the stream requests with `NetOpen` in place of `NetConnect`, the bound of a decision coroutine, which can then not ask the request its module fronts.

#### Scenario: A decision coroutine asking a connect
- GIVEN a decision coroutine bounded by `NetOpenIo`
- WHEN it asks `Io::connect`
- THEN it fails to compile

## MODIFIED Requirements

### Requirement: One vocabulary per application

`app!` and `app_async!` SHALL declare an application's vocabulary with its modules (see "An application declares its catalogue with app!"). `vocab!` SHALL generate a vocabulary alone, for io-free's groups, a layer's inner vocabulary and tests: the vocabulary, the sum of what its requests yield (`Yield`) and the sum of what the host replies with (`Output`), and `Yields` for each request. A request SHALL name what it yields `Params` and what the host replies with `Output`; `Io::r#yield` SHALL yield a request generically, returning a `Yielding` future; the object answering a request SHALL be an `Answer`, answering through `reply`. Coroutines SHALL bound their vocabulary by the requests they ask, never by a concrete vocabulary, so one coroutine runs under any vocabulary holding them. Each vocabulary a coroutine runs over compiles a copy of it in the crate picking the vocabulary, so a binary SHOULD drive a protocol over one vocabulary: when it already drives the protocol over the protocol's own vocabulary, it SHOULD run it there inside a layer forwarding into the application's, rather than over the application's vocabulary as well.

#### Scenario: Two protocols, one catalogue
- GIVEN an application whose catalogue holds the net and process modules
- WHEN coroutines of two protocols run on its `App`
- THEN the same modules answer both

#### Scenario: A protocol already driven over its own vocabulary
- GIVEN a binary driving a protocol over the protocol's own vocabulary (through its blocking client, say)
- WHEN it needs the same session under its own vocabulary
- THEN it runs the session over the protocol's vocabulary inside a layer forwarding into its own, and the session's code is compiled once

### Requirement: Requests live in the module of their group

Each request SHALL live in the module of its group, the path naming its domain then its target: streams in `net` (read, write, close), with `net::connect`, `net::tls`, `net::wait` and `net::datagram`; files, directories and paths in `fs::file`, `fs::dir` and `fs::path`; `time`, `random`, `process`, `env` and `notify` alone. Each group's `Io` methods SHALL live beside its requests, the `io` module keeping the token and `Io::r#yield`, and each request's `Route` beside its definition. No module SHALL re-export another's items.

#### Scenario: A wait imported
- GIVEN a coroutine asking a wait
- WHEN it imports the request
- THEN it names `io_free::net::wait::NetWait`, and `Io::wait` comes with the token

### Requirement: A connection names its network profile

A connection SHALL ask a `NetConnectTo`, its endpoint and a `NetProfile`, an opaque number the application assigns to a set of TLS settings (trusted certificates, client certificate, provider). The host SHALL open the stream with the settings of that profile, and SHALL upgrade a stream to TLS with the settings of the profile it was opened with. A proxy SHALL NOT be a profile setting: a net module's coroutine decides it.

#### Scenario: Two backends, two profiles
- GIVEN a host holding profile 0 trusting the system roots and profile 1 trusting a private CA
- WHEN one coroutine connects with profile 0 and another with profile 1
- THEN each stream is verified against the trust of its own profile

### Requirement: A run dropped mid-command is told

A pump dropped once resumed and before its coroutine completed (an async host's timeout or `select`, a blocking host returning early, a panic unwinding through it) SHALL mark out of step every open stream its run touched and did not close (`HostBuffers::mark_out_of_step`); a pump never resumed or completed SHALL mark nothing. A pump nested in a live pump's answer over the same buffers SHALL run as usual. A request on a stream out of step (`HostBuffers::out_of_step`) SHALL be answered by the pump itself, unseen by the host, with `NetError::Failed` whose source is `NetOutOfStep`, and a peek on it SHALL be lent no byte; requests on other streams, connects and closes SHALL go through. A request SHALL name the streams it touches (`Request::handles`), the one it closes (`Request::closes`) and its refusal (`Request::refuse`), none by default and implemented by every network request; `vocab!` SHALL delegate to them, groups included. A run SHALL track at most `RUN_STREAMS` (8) open streams without allocating: a request on one more SHALL be refused with `NetTooManyStreams` as source until the run closes one. Removing a stream (`HostBuffers::remove`), as a host closing it does, SHALL clear its mark. A future leaked instead of dropped (`mem::forget`) never drops its pump, so it marks nothing.

#### Scenario: A command timed out by the host
- GIVEN an async host lending its buffer to each run, and a command whose reply has not come
- WHEN the host drops the future of that run, then the reply comes, then it runs another command on that stream
- THEN the second command fails with `NetOutOfStep` before anything is written or read, and the reply stays on the wire

#### Scenario: A run dropped on one stream of two
- GIVEN a run reading on stream 1 while stream 2 is open
- WHEN it is dropped mid-reply
- THEN requests on stream 1 are refused, and a run on stream 2 or on a new connection goes through

#### Scenario: A run completed
- GIVEN an async host lending its buffer to each run
- WHEN a run is pending for a while, then completes
- THEN its streams stay in step and the next run runs

#### Scenario: A pump nested in an answer
- GIVEN a host answering a request with a pump of its own over the same buffers, lent through the answer
- WHEN the nested pump runs while the outer one waits for its answer
- THEN the nested pump's requests reach the host, and no stream is marked once both complete

#### Scenario: A host panicking mid-run
- GIVEN a host whose pump handed out a request on a stream
- WHEN the host panics and the pump is dropped while unwinding
- THEN that stream is out of step

#### Scenario: A stream closed
- GIVEN a stream out of step
- WHEN the session closes it, its buffer removed
- THEN its mark is gone and a run on a stream of that number runs

#### Scenario: Too many streams in one run
- GIVEN a run that already touched `RUN_STREAMS` open streams
- WHEN it asks a request on one more
- THEN the request is refused with `NetTooManyStreams`, until the run closes a stream

### Requirement: A server accepts TLS with its own settings

Capability: requests. `NetTlsAccept` SHALL ask the server side of a TLS handshake on an open stream, naming the stream and the application protocols the coroutine accepts through ALPN, most preferred first, none skipping ALPN. The host SHALL handshake with its own server settings (certificate, key, client authentication), which the request SHALL NOT carry. The request SHALL fail as any network request, SHALL implement `Forward`, its protocols going down as asked. It SHALL belong to the `Net` group and route to `slot::Net`, served by the module owning the stream, and SHALL stay out of `NetIo`, which client coroutines are bounded by: a client never accepts TLS.

#### Scenario: STARTTLS on a server
- GIVEN an SMTP server coroutine reading STARTTLS and answering that it is ready
- WHEN it accepts TLS with `Io::tls_accept`, accepting `smtp`
- THEN the host receives the stream and `smtp`, and no certificate name

#### Scenario: A server accept through a layer
- GIVEN a layer forwarding every request of a server coroutine below
- WHEN the coroutine accepts TLS
- THEN the host below receives the accept with the protocols the coroutine asked

## REMOVED Requirements

None.
