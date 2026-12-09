---
cairn: spec
capability: vocabulary
status: current
---

# Vocabulary

How an application declares the requests its modules answer, how it runs coroutines on them, and how coroutines and layers ask them.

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

### Requirement: Groups and capabilities

An entry written `Name(group path)` SHALL embed a whole group of requests in one variant, so a host shared by every application can answer it. An entry MAY carry attributes, `#[cfg]` included: with every entry gated out, the vocabulary SHALL be empty, and so SHALL the host's match. `capability!` SHALL declare a trait whose bounds depend on a cfg, every type having it when the cfg is off.

#### Scenario: A network host shared by applications
- GIVEN a vocabulary embedding the network group
- WHEN a coroutine asks a network request
- THEN the host receives the group's own sum in one variant

### Requirement: Layers forward what they leave alone

For a vocabulary without groups, `vocab!` SHALL generate a `forward` method on the request sum, asking the request one level down and handing the reply, error included, to the layer's own pump, and SHALL implement `Relay` so that a layer forwarding everything is written once for any vocabulary. `forward` SHALL take the answer of any vocabulary yielding its entries, so a group's sum forwards from a vocabulary embedding it. It SHALL hold entries gated by `#[cfg]`, and stay uncallable, not broken, when a request lacks `Forward`. A `Forward` SHALL be free to ask several requests below before answering once. A forwarded read SHALL take the bytes already unread below, or the end of the stream, before asking the host for more, SHALL copy as many as the layer's buffer grows to hold and leave the rest below, and SHALL answer `NetError::BufferFull` to the inner read when not a byte fits. A forwarded wait SHALL move a stream's bytes up as a forwarded read does, a datagram whole or not at all, and SHALL pass a deadline or a notification up as is. A forwarded close SHALL forget the layer's buffer for that stream. `forward` SHALL NOT fail.

#### Scenario: A layer over a session
- GIVEN a layer running a coroutine in its own pump over a vocabulary with a gated entry
- WHEN it forwards every request
- THEN the coroutine completes as if driven directly

#### Scenario: A layer's buffer full
- GIVEN a layer whose buffer for a stream reached its limit
- WHEN it forwards the inner coroutine's read
- THEN the inner coroutine gets `NetError::BufferFull`, and the bytes below stay unread

#### Scenario: A reply left below a layer
- GIVEN a peer sending a reply in one read, larger than the layer's buffer is yet, then waiting
- WHEN the inner coroutine reads the reply through the layer
- THEN it gets the whole reply and the host receives one read

#### Scenario: A wait across two layers
- GIVEN two layers forwarding every request over a coroutine waiting on a socket
- WHEN the host answers its wait with a datagram, then the next with its deadline
- THEN the coroutine sees the datagram whole, then the deadline, each with the host's clock, and no layer keeps a byte of the datagram

### Requirement: A layer takes its coroutine pinned

The crate SHALL document a layer as taking its inner coroutine pinned by its caller, `Pin<&mut F>`, and handing it to its pump as is, so that each level costs its own pump, forward and buffer and no copy of the coroutine below. Every layer the crate shows SHALL take this shape.

#### Scenario: Two layers over a large coroutine
- GIVEN a coroutine holding 4 KiB across its requests
- WHEN two layers forwarding everything run it, each given the level below pinned
- THEN each layer's future stays under 1 KiB, and the coroutine completes as if driven directly

### Requirement: A layer picks out the requests it answers

`vocab!` SHALL implement `Yields::take` for every entry, a group's included, giving the request out of the sum or the sum back whole, and a gated entry SHALL have it under its gate only. `Driver` and `Pump` SHALL take an unsized future (`dyn Future`), so that one layer runs coroutines of several types side by side.

#### Scenario: A layer answering binds itself
- GIVEN a layer answering binds and passing every other request down
- WHEN its inner coroutine binds, then sends
- THEN `take` gives the layer the bind, and gives the send back whole to pass down

#### Scenario: A pump over a boxed coroutine
- GIVEN a coroutine boxed as `Pin<Box<dyn Future>>`
- WHEN a pump runs it
- THEN it completes as a sized one would

### Requirement: An application declares its catalogue with app!

`app!` SHALL take one line per module, `field: path;`, each path naming a Rust module that exports `Module<'a>` and `Slot`, and SHALL generate `App<'a>` holding the modules (`App::modules`, an `AppModules`) and the read buffers, the vocabulary `AppVocab` with its sums `AppYield` and `AppOutput<'o>`, `App::new`, `App::close` and the implementation of `Run`. `app_async!` SHALL take the same lines and generate the same items, implementing `RunAsync` instead, `App::close` then being asynchronous: an application picks its runtime by the macro's name, since no macro can tell a module serving blocking from one serving asynchronously. The catalogue SHALL be flat: a request yielded by any coroutine run on the `App`, a module's own coroutine included, SHALL reach the module of its slot. A request no module serves SHALL fail to compile where a coroutine asking it is run; two modules in one slot SHALL fail to compile. The generated names being fixed, an application SHALL declare one catalogue per Rust module. A catalogue whose modules all borrow nothing SHALL still compile.

#### Scenario: A library coroutine run on the catalogue
- GIVEN an `App` whose catalogue holds a net module and an environment module
- WHEN the application runs a library's session on it
- THEN each network request reaches the net module, with no match written by the application

#### Scenario: A module overridden
- GIVEN two catalogues differing only by their environment module
- WHEN the same connect runs on each
- THEN each environment module answers in its slot, and the net module of each decides its route from that answer

### Requirement: A request names its slot

Each request SHALL name the slot of the catalogue serving it through `Route`, implemented by the crate defining the request. io-free SHALL route its own: `slot::Net` (the `Net` group, which SHALL hold every network request: `NetRead`, `NetWrite`, `NetConnect`, `NetOpen`, `NetTlsUpgrade`, `NetTlsAccept`, `NetClose`, `NetBind`, `NetSendTo` and `NetWait`), `slot::Fs`, `slot::Process`, `slot::Time` (the `Time` group), `slot::Random`, `slot::Env` and `slot::Notify`. Streams and datagram sockets SHALL share one slot, so one module holds every handle in one table and `NetClose` closes either kind. A request served alone MAY be its own slot. A request SHALL be the vocabulary of itself alone (`Vocab` and `Yields<Q>` for every `Q: Request`), so a module serving one request names it as its vocabulary.

#### Scenario: An application's own request
- GIVEN an application defining a request routed to itself as its slot
- WHEN a module serving it is named in the catalogue
- THEN a coroutine asking it reaches that module, with no `vocab!` written

#### Scenario: One table for streams and sockets
- GIVEN a catalogue whose only module serves the `Net` group
- WHEN a coroutine connects a stream, binds a socket, accepts TLS on the stream, waits on both and closes both
- THEN every request reaches that module, the socket numbered from the same table as the stream

### Requirement: A module serves what it declares

A module SHALL implement `Module<'a>`, naming what it serves (a request or a group) and its view, `Arc<View>`, `&'a View` or `()`, and `Serve<Q, V>`, or `ServeAsync<Q, V>` under an asynchronous runtime, for what it serves, `V` being the application's vocabulary. The Rust module holding it SHALL export `pub type Module<'a>` and `pub type Slot`, the slot written only there; a module claiming the wrong slot SHALL fail to compile, its own requests then reaching no module. `ServeAsync::serve` SHALL be a plain `async fn`: only the catalogue calls it, on concrete types, which see its `Send`.

#### Scenario: One module for both runtimes
- GIVEN a module implementing `Serve` and `ServeAsync`
- WHEN a blocking catalogue and an asynchronous one both name it
- THEN each runs the same library commands through it

### Requirement: A module may serve through a coroutine

A module MAY answer a request through a coroutine of its own (`Serve::front`, `ServeAsync::front`, none by default), which borrows nothing of the module; the catalogue SHALL run it in a nested pump dispatched by the same `App`, over the read buffers lent by the outer answer, and SHALL answer the outer request with its output. Every request of a module with a front SHALL go through that front, at any depth: no mask tells a front's own requests apart. A front SHALL ask a lower request its module serves plainly (`NetOpen` for a `NetConnect`), never the one it fronts, which would nest it without end. A blocking nested run SHALL live on the stack and allocate nothing; an asynchronous one SHALL be boxed once per front run, the nested dispatch being a recursive future.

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

`App::new` SHALL take the application's configuration only, borrowed for `'c`, decoupled from the modules' `'a`, each module's view taken from it through `FromConfig`: `()` from any configuration, `Arc<View>` cloned where the configuration is `AsRef<Arc<View>>`, `&'a View` where it is `AsRef<View>` and outlives `'a`. A module owning its view (`()`, `Arc<View>`) SHALL leave the `App` free of the configuration's borrow, so an `App<'static>` is built from a configuration living less and kept beside a long-lived session without leaking anything; a module borrowing its view SHALL keep working, the `App` then living as long as that borrow. A module needing settings SHALL get them from its view, never from a setter.

#### Scenario: A configuration missing a view
- GIVEN a catalogue whose module declares a view
- WHEN the application's configuration does not implement `AsRef` of that view
- THEN `App::new` fails to compile, naming the missing `AsRef`

#### Scenario: An App outliving its configuration
- GIVEN a catalogue whose modules share their views (`Arc<View>`)
- WHEN an `App<'static>` is built from a configuration dropped right after
- THEN coroutines run on it with that configuration's views

#### Scenario: A shared view beside a borrowed one
- GIVEN a catalogue holding a module sharing its view and one borrowing a sink from the configuration
- WHEN the `App` is built and a coroutine asks both
- THEN each module answers from its own view

### Requirement: The application sizes the read buffers

`App::new` SHALL build one read buffer per stream growing from `app::READ_CAPACITY` (4 KiB) to `app::READ_LIMIT` (1 MiB), and `App::buffers` SHALL be public, so an application whose protocols read larger replies replaces it before its first run.

#### Scenario: A limit too small
- GIVEN an application replacing the buffers with a limit of 8 bytes
- WHEN a session reads a longer greeting
- THEN the read fails with `NetError::BufferFull`

### Requirement: Applications run coroutines on their App

`Run::run` SHALL take a function building the coroutine from an `Io`, pump it to completion over the catalogue and return its output, through `Run::pump` over a `dyn Future`, so the loop compiles once per output type. `RunAsync::run` SHALL do the same as a future spelled `impl Future + Send`, the coroutine `Send`. An `App` SHALL be used from one thread at a time; a pool SHALL be several `App`.

#### Scenario: An asynchronous run
- GIVEN an `app_async!` catalogue whose modules answer after a pending poll
- WHEN a session connecting through a front runs on it
- THEN the run future is `Send`, and it completes as a blocking run would

### Requirement: A stream is closed on the App

`App::close` SHALL close a stream through the catalogue's `NetClose` and then forget its buffer, clearing its out-of-step mark even when the host failed to close it. It SHALL exist for a catalogue serving `NetClose` only.

#### Scenario: A stream back in step
- GIVEN a stream out of step after a run dropped mid-read
- WHEN the application calls `App::close` on it
- THEN the mark is gone, and a later run on that handle reaches the host

### Requirement: Libraries extend Run

`run_traits!` SHALL generate a library's two extension traits, over `Run` and `RunAsync`, from one list of commands, each implemented for every runner whose vocabulary has the library's capability trait, one method per command running the command's coroutine with `run`. A protocol library SHALL expose its commands to applications so, and SHALL NOT ship a client building its own host.

#### Scenario: A command called on the App
- GIVEN an application importing a library's `EchoRun`
- WHEN it calls `app.echo_say(handle, line)`
- THEN the command runs as `app.run` would run it, through the same modules
