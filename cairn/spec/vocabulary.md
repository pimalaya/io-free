---
cairn: spec
capability: vocabulary
status: current
---

# Vocabulary

How an application declares the requests its modules answer, how it runs coroutines on them, and how coroutines and layers ask them.

### Requirement: The core names no request

io-free SHALL define no request: every request, with its errors, its `Io` methods and its slot, SHALL live in the crate defining it, one crate per domain for the system's (io-net, io-fs, ...). The core SHALL offer the hooks such a crate plugs into: `Fallible` (a request's failed reply, which `Answer::fail` answers), `Lend` (a request answered by lending a handle's unread bytes, which `Answer::lend` answers and `PeekOrRead` falls back on), `Request::refuse` with `Refused`, `Viewed` with `Answer::viewed` (bytes answered with the peer of a message and the host's clock), `HostBuffers::drain` and `forward::copy`.

Bytes answered through `Answer::viewed` with a peer SHALL be a message: what the coroutine leaves unconsumed SHALL be dropped once it returns, so the next answer starts on the next message. Bytes answered with no peer SHALL stay unread for the next request, as a read's.

#### Scenario: A message half read
- GIVEN a host answering a request through `Answer::viewed` with a 4-byte message from a peer, the coroutine consuming 2 bytes
- WHEN a 2-byte message comes next
- THEN the coroutine sees those 2 bytes only, and the buffer holds nothing once it returns

#### Scenario: A request crate of a third party
- GIVEN a crate defining a read request (`Lend`), a clock request, their slots, their group macro and their `Io` methods as an extension trait
- WHEN an application runs on `app!` a coroutine reading a line through a peek-or-read, then asking the clock
- THEN the pump answers what the buffer holds, the host answers the rest, and the coroutine is `Send` under `RunAsync`

#### Scenario: The line held
- GIVEN io-free's sources
- WHEN its CI runs its guard
- THEN no type of io-free implements `Request`

### Requirement: One vocabulary per application

`app!` and `app_async!` SHALL declare an application's vocabulary with its modules (see "An application declares its catalogue with app!"). `vocab!` SHALL generate a vocabulary alone, for a domain crate's groups, a layer's inner vocabulary and tests: the vocabulary, the sum of what its requests yield (`Yield`) and the sum of what the host replies with (`Output`), and `Yields` for each request. A request SHALL name what it yields `Params` and what the host replies with `Output`; `Io::r#yield` SHALL yield a request generically, returning a `Yielding` future; the object answering a request SHALL be an `Answer`, answering through `reply`. Coroutines SHALL bound their vocabulary by the requests they ask, never by a concrete vocabulary, so one coroutine runs under any vocabulary holding them. Each vocabulary a coroutine runs over compiles a copy of it in the crate picking the vocabulary, so a binary SHOULD drive a protocol over one vocabulary: when it already drives the protocol over the protocol's own vocabulary, it SHOULD run it there inside a layer forwarding into the application's, rather than over the application's vocabulary as well.

#### Scenario: Two protocols, one catalogue
- GIVEN an application whose catalogue holds the net and process modules
- WHEN coroutines of two protocols run on its `App`
- THEN the same modules answer both

#### Scenario: A protocol already driven over its own vocabulary
- GIVEN a binary driving a protocol over the protocol's own vocabulary (through its blocking client, say)
- WHEN it needs the same session under its own vocabulary
- THEN it runs the session over the protocol's vocabulary inside a layer forwarding into its own, and the session's code is compiled once

### Requirement: Groups and capabilities

An entry written `Name(group path)` SHALL embed a whole group of requests in one variant, so a host shared by every application can answer it. The group's macro MAY live in any crate: `vocab!` SHALL hand it its own path, so the group's crate re-exports nothing of io-free. An entry MAY carry attributes, `#[cfg]` included: with every entry gated out, the vocabulary SHALL be empty, and so SHALL the host's match. `capability!` SHALL declare a trait whose bounds depend on a cfg, every type having it when the cfg is off.

#### Scenario: A group of another crate
- GIVEN a crate defining a group of two requests and its macro
- WHEN an application's vocabulary embeds it
- THEN a coroutine asking either request reaches the host as the group's own sum, in one variant

### Requirement: Layers forward what they leave alone

For a vocabulary without groups, `vocab!` SHALL generate a `forward` method on the request sum, asking the request one level down and handing the reply, error included, to the layer's own pump, and SHALL implement `Relay` so that a layer forwarding everything is written once for any vocabulary. `forward` SHALL take the answer of any vocabulary yielding its entries, so a group's sum forwards from a vocabulary embedding it. It SHALL hold entries gated by `#[cfg]`, and stay uncallable, not broken, when a request lacks `Forward`. A `Forward` SHALL be free to ask several requests below before answering once. `forward` SHALL NOT fail.

`forward::copy` SHALL move the bytes a view below holds into the layer's buffer for a stream, as many as the buffer grows to hold, leaving the rest unread below; copying an empty view SHALL record the end of the stream, and the copy SHALL fail with `ReadBufferFull` only when not a byte fits. A layer's buffer for a stream SHALL be forgotten when the layer's pump hands out its close (see "A run dropped mid-command is told"), so a forwarded close does nothing of its own.

#### Scenario: A layer over a session
- GIVEN a layer running a coroutine in its own pump over a vocabulary with a gated entry
- WHEN it forwards every request
- THEN the coroutine completes as if driven directly

#### Scenario: A copy into a full buffer
- GIVEN a layer whose buffer for a stream reached its limit, and a view below holding bytes
- WHEN a forward copies the view
- THEN the copy fails with `ReadBufferFull`, and the bytes below stay unread

#### Scenario: A copy larger than the buffer is yet
- GIVEN a view below holding more bytes than the layer's buffer holds yet, under its limit
- WHEN a forward copies the view
- THEN the layer's buffer grows and takes them all, and nothing stays below

#### Scenario: A stream closed through a layer
- GIVEN a layer whose buffer holds unread bytes for a stream
- WHEN the inner coroutine closes that stream
- THEN the layer's buffer for it is gone, whatever the host below answers

### Requirement: A layer takes its coroutine pinned

The crate SHALL document a layer as taking its inner coroutine pinned by its caller, `Pin<&mut F>`, and handing it to its pump as is, copying no coroutine below. Every layer the crate shows SHALL take this shape.

#### Scenario: Two layers over a large coroutine
- GIVEN a coroutine holding 4 KiB across its requests
- WHEN two layers forwarding everything run it, each given the level below pinned
- THEN each layer's future stays under 1 KiB, and the coroutine completes as if driven directly

### Requirement: A layer picks out the requests it answers

`vocab!` SHALL implement `Yields::take` for every entry, a group's included, giving the request out of the sum or the sum back whole, and a gated entry SHALL have it under its gate only. `Driver` and `Pump` SHALL take an unsized future (`dyn Future`), so one layer runs coroutines of several types.

#### Scenario: A layer answering binds itself
- GIVEN a layer answering binds and passing every other request down
- WHEN its inner coroutine binds, then sends
- THEN `take` gives the layer the bind, and gives the send back whole to pass down

#### Scenario: A pump over a boxed coroutine
- GIVEN a coroutine boxed as `Pin<Box<dyn Future>>`
- WHEN a pump runs it
- THEN it completes as a sized one would

### Requirement: An application declares its catalogue with app!

`app!` SHALL take one line per module, `field: path;`, each path naming a Rust module that exports `Module<'a>` and `Slot`, and SHALL generate `App<'a>` holding the modules (`App::modules`, an `AppModules`) and the read buffers, the vocabulary `AppVocab` with its sums `AppYield` and `AppOutput<'o>`, `App::new`, `App::with_buffers` with its `AppWithBuffers` (see "A run may borrow read buffers kept out of the App") and the implementation of `Run` for both. `app_async!` SHALL generate the same items from the same lines, implementing `RunAsync` instead: an application picks its runtime by the macro's name.

The catalogue SHALL be flat: a request yielded by any coroutine run on the `App`, a module's own coroutine included, SHALL reach the module of its slot. A request no module serves SHALL fail to compile where a coroutine asking it is run, and so SHALL two modules in one slot. An application SHALL declare one catalogue per Rust module, the generated names being fixed. A catalogue whose modules all borrow nothing SHALL still compile.

A line MAY start with one `#[cfg(..)]`, so that one catalogue follows the application's features. A line gated out SHALL add no variant, field, slot or `App::new` bound, and its path SHALL never be read, so it may name a crate the build leaves out; a catalogue with one line left, or none, SHALL compile without warnings. A field SHALL name one line: a module picked by feature is a Rust module re-exporting the right `Module` and `Slot` under cfgs of its own. A gated line's path SHALL resolve from a child module glob-importing the invoking one (a `crate::` path, an extern crate, a name of the invoking module); lines without a cfg SHALL resolve as written in the invoking module.

#### Scenario: A library coroutine run on the catalogue
- GIVEN an `App` whose catalogue holds a net module and an environment module
- WHEN the application runs a library's session on it
- THEN each network request reaches the net module, with no match written by the application

#### Scenario: A module overridden
- GIVEN two catalogues differing only by their environment module
- WHEN the same connect runs on each
- THEN each environment module answers in its slot, and the net module of each decides its route from that answer

#### Scenario: A catalogue line following a feature
- GIVEN one catalogue whose net line is gated by the network feature
- WHEN the application builds without it
- THEN the `App` holds no net module, its vocabulary no net variant or slot, `App::new` asks no net view, and the net module's crate need not be built

### Requirement: A request names its slot

Each request SHALL name the slot of the catalogue serving it through `Route`, implemented by the crate defining the request; io-free SHALL define no slot. A request served alone MAY be its own slot. A request SHALL be the vocabulary of itself alone (`Vocab` and `Yields<Q>` for every `Q: Request`), so a module serving one request names it as its vocabulary.

#### Scenario: An application's own request
- GIVEN an application defining a request routed to itself as its slot
- WHEN a module serving it is named in the catalogue
- THEN a coroutine asking it reaches that module, with no `vocab!` written

### Requirement: A module serves what it declares

A module SHALL implement `Module<'a>`, naming what it serves (a request or a group) and its view, `Arc<View>`, `&'a View` or `()`, and `Serve<Q, V>`, or `ServeAsync<Q, V>` under an asynchronous runtime, for what it serves, `V` being the application's vocabulary. The Rust module holding it SHALL export `pub type Module<'a>` and `pub type Slot`, the slot written only there; a module claiming the wrong slot SHALL fail to compile. `ServeAsync::serve` SHALL be a plain `async fn`.

#### Scenario: One module for both runtimes
- GIVEN a module implementing `Serve` and `ServeAsync`
- WHEN a blocking catalogue and an asynchronous one both name it
- THEN each runs the same library commands through it

### Requirement: A module may serve through a coroutine

A module MAY answer a request through a coroutine of its own (`Serve::front`, `ServeAsync::front`, none by default), which borrows nothing of the module; the catalogue SHALL run it in a nested pump dispatched by the same `App`, over the read buffers lent by the outer answer, and SHALL answer the outer request with its output.

Every request of a module with a front SHALL go through that front, at any depth, its own included. A front SHALL ask a lower request its module serves plainly (io-net's `NetOpen` for a `NetConnect`), never the one it fronts. A blocking nested run SHALL live on the stack and allocate nothing; an asynchronous one SHALL be boxed once per front run.

#### Scenario: A connection through a proxy
- GIVEN a test module serving a test connect and a test open, whose front reads a test environment request and finds a proxy
- WHEN a session asks the connect to `example.org:143`
- THEN the front asks the environment, then the open to the proxy, writes the tunnel request and reads its answer, and the session receives the handle

#### Scenario: A connection with no proxy
- GIVEN the same module with no proxy in the environment
- WHEN the session asks the same connect
- THEN the host sees a single open to `example.org:143`

#### Scenario: Bytes past the proxy's answer
- GIVEN a proxy sending its answer and the server's greeting in one read
- WHEN the session reads the greeting
- THEN it gets it from the lent buffer, and the host receives no second read

### Requirement: The configuration is the only argument

`App::new` SHALL take the application's configuration only, borrowed for `'c`, decoupled from the modules' `'a`, each module's view taken from it through `FromConfig`: `()` from any configuration, `Arc<View>` cloned where the configuration is `AsRef<Arc<View>>`, `&'a View` where it is `AsRef<View>` and outlives `'a`.

A module owning its view (`()`, `Arc<View>`) SHALL leave the `App` free of the configuration's borrow, so an `App<'static>` outlives its configuration; a module borrowing its view SHALL keep the `App` within that borrow. A module needing settings SHALL get them from its view, never from a setter.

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

`App::new` SHALL build one read buffer per stream growing from `app::READ_CAPACITY` (4 KiB) to `app::READ_LIMIT` (1 MiB), and `App::buffers` SHALL be public, for an application to replace before its first run.

#### Scenario: A limit too small
- GIVEN an application replacing the buffers with a limit of 8 bytes
- WHEN a session reads a longer greeting
- THEN the read fails with its request's error for a full buffer (io-net's `NetError::BufferFull`)

### Requirement: Applications run coroutines on their App

`Run::run` SHALL take a function building the coroutine from an `Io`, pump it to completion over the catalogue and return its output, through `Run::pump` over a `dyn Future`, compiled once per output type. `RunAsync::run` SHALL do the same as a future spelled `impl Future + Send`, the coroutine `Send`. An `App` SHALL be used from one thread at a time; a pool SHALL be several `App`.

#### Scenario: An asynchronous run
- GIVEN an `app_async!` catalogue whose modules answer after a pending poll
- WHEN a session connecting through a front runs on it
- THEN the run future is `Send`, and it completes as a blocking run would

### Requirement: A run may borrow read buffers kept out of the App

`App::with_buffers` SHALL return an `AppWithBuffers` over the `App`'s modules and read buffers the caller keeps, implementing `Run` for an `app!` catalogue and `RunAsync` for an `app_async!` one, so that a session whose streams outlive its `App` (an `App` borrowing a resource for one call) keeps the streams' unread bytes and out-of-step marks without moving them. A pump dropped on it SHALL mark the borrowed buffers, during an unwind as on an early return or a dropped future. The `App`'s own buffers SHALL be untouched by such a run. An application SHOULD hold one `App` for as long as its sessions, and build one per call over borrowed buffers only when a module borrows a resource for one call.

#### Scenario: A panic on borrowed buffers
- GIVEN a session keeping its read buffers, and an `App` built for one call
- WHEN a run over `app.with_buffers(&mut buffers)` panics mid-read
- THEN the session's buffers mark the stream out of step, the `App`'s own do not, and the next run on the session's is refused `OutOfStep` until the stream is closed

#### Scenario: A run dropped over borrowed buffers
- GIVEN an asynchronous catalogue and a session keeping its read buffers
- WHEN a run over them is dropped while its read waits
- THEN the session's buffers mark the stream out of step, and the next call's `App` over them is refused `OutOfStep`, unseen by its host

#### Scenario: Unread bytes cross Apps
- GIVEN a run over borrowed buffers reading one line of two the peer sent
- WHEN the next call's `App` runs over the same buffers
- THEN it reads the second line from them, asking the host nothing

### Requirement: Libraries extend Run

`run_traits!` SHALL generate a library's two extension traits, over `Run` and `RunAsync`, from one list of commands, each implemented for every runner whose vocabulary has the library's capability trait, one method per command running the command's coroutine with `run`. A protocol library SHALL expose its commands so, and SHALL NOT ship a client building its own host.

#### Scenario: A command called on the App
- GIVEN an application importing a library's `EchoRun`
- WHEN it calls `app.echo_say(handle, line)`
- THEN the command runs as `app.run` would run it, through the same modules
