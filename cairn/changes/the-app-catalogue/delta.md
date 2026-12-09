---
cairn: delta
change: the-app-catalogue
---

## ADDED Requirements

### Requirement: An application declares its catalogue with app!

Capability: vocabulary. `app!` SHALL take one line per module, `field: path;`, and SHALL generate `App<'a>` holding the modules and the read buffers, the vocabulary `AppVocab` with its sums `AppYield` and `AppOutput<'b>`, `App::new` and the implementation of `Run` or `RunAsync`. The catalogue SHALL be flat: a request yielded by any coroutine run on the `App`, a module's own coroutine included, SHALL reach the module serving it. A request no module serves SHALL fail to compile where a coroutine asking it is run.

#### Scenario: A library coroutine run on the catalogue
- GIVEN an `App` whose catalogue holds the net and env modules
- WHEN the application runs an IMAP coroutine on it
- THEN each network request reaches the net module, with no match written by the application

#### Scenario: A module overridden
- GIVEN an application declaring its own net module
- WHEN it names that module in place of io-free-hosts' one
- THEN every network request reaches its module, and nothing else changes

### Requirement: A module serves what it declares

Capability: vocabulary. A module SHALL declare its type, the requests or groups it serves and how it is built, through `host!`. A host SHALL implement `Serve<Q>`, or `ServeAsync<Q>` under an asynchronous runtime, for each request or group it serves. Two modules serving the same request SHALL fail to compile.

#### Scenario: One host for streams and datagrams
- GIVEN a net module serving the `Net` and `Datagram` groups with one host
- WHEN a coroutine waits on a stream and a datagram socket at once
- THEN both handles come from one table, and the wait is answered by that host

### Requirement: A module may serve through a coroutine

Capability: vocabulary. A module MAY answer a request by running a coroutine of its own in a nested pump dispatched by the same `App`, its read buffers lent through the outer answer, and SHALL answer the outer request once that coroutine completes.

#### Scenario: A connection through a SOCKS5 proxy
- GIVEN a net module whose configuration view routes the profile through a SOCKS5 proxy
- WHEN an IMAP coroutine asks `NetConnect` to `imap.example.org:993`
- THEN the module's coroutine yields `NetConnect` to the proxy, the handshake's writes and reads, then `NetTlsUpgrade` to `imap.example.org`, and the IMAP coroutine receives the handle

#### Scenario: A connection with no proxy
- GIVEN the same module with no proxy configured for the profile
- WHEN the IMAP coroutine asks the same `NetConnect`
- THEN the host sees a single `NetConnect` to `imap.example.org:993`

### Requirement: The configuration is the only argument

Capability: vocabulary. `App::new` SHALL take the application's configuration only, bounded by `AsRef<View>` for the view of each module that declares one. A module with a default SHALL be built with it; a module needing settings SHALL get them from its view. No module setting SHALL be left to a setter.

#### Scenario: A configuration missing a view
- GIVEN a catalogue whose net module declares a view
- WHEN the application's configuration does not implement `AsRef` of that view
- THEN `App::new` fails to compile

### Requirement: Applications run coroutines on their App

Capability: vocabulary. `Run::run` SHALL take a function building the coroutine from an `Io`, pump it to completion over the catalogue and return its output, the coroutine pinned behind a `dyn Future` so the loop compiles once per output type. `RunAsync::run` SHALL do the same as an `async fn`. An `App` SHALL be usable from one thread at a time; a pool SHALL be several `App`.

#### Scenario: A pool of workers
- GIVEN four `App` built from one shared configuration
- WHEN four threads each run a fetch on their own
- THEN each pumps its own coroutine over its own modules, and the configuration's secrets were resolved once

### Requirement: Libraries extend Run

Capability: vocabulary. A protocol library SHALL expose its commands to applications as generated extension traits over `Run` and `RunAsync`, implemented for every runner whose vocabulary holds the requests they ask, and SHALL NOT ship a client building its own host.

#### Scenario: A command called on the App
- GIVEN an application importing `ImapRun`
- WHEN it calls `app.imap_mailbox_list(&session)`
- THEN the command runs as `app.run` would run it, through the same modules

### Requirement: The environment is asked of the host

Capability: requests. `EnvGet` SHALL ask the value of one environment variable, answered as absent when unset.

#### Scenario: A system proxy
- GIVEN a profile whose proxy is the system's
- WHEN the net module's coroutine connects
- THEN it asks `ALL_PROXY` and `no_proxy` through `EnvGet` before deciding

### Requirement: Notifications are asked of the host

Capability: requests. `NotifySend` SHALL ask the host to show one notification, a summary and a body, and SHALL fail without ending the coroutine when no notification service answers.

#### Scenario: No notification service
- GIVEN a host with no notification daemon
- WHEN a coroutine asks `NotifySend`
- THEN the request fails and the coroutine goes on

## MODIFIED Requirements

### Requirement: One vocabulary per application

`app!` SHALL declare an application's vocabulary with its modules (see "An application declares its catalogue with app!"). `vocab!` SHALL generate a vocabulary alone, for io-free's groups, a layer's inner vocabulary and tests: the vocabulary, the sum of what its requests yield (`Yield`) and the sum of what the host replies with (`Output`), and `Yields` for each request. A request SHALL name what it yields `Params` and what the host replies with `Output`; `Io::r#yield` SHALL yield a request generically, returning a `Yielding` future; the object answering a request SHALL be an `Answer`, answering through `reply`. Coroutines SHALL bound their vocabulary by the requests they ask, never by a concrete vocabulary, so one coroutine runs under any vocabulary holding them. Each vocabulary a coroutine runs over compiles a copy of it in the crate picking the vocabulary, so a binary SHOULD drive a protocol over one vocabulary.

#### Scenario: Two protocols, one catalogue
- GIVEN an application whose catalogue holds the net and process modules
- WHEN coroutines of two protocols run on its `App`
- THEN the same modules answer both

### Requirement: A connection names its network profile

A connection SHALL ask a `NetConnectTo`, its endpoint and a `NetProfile`, an opaque number the application assigns to a set of TLS settings. The net module SHALL hand each profile's TLS settings to its host from its configuration view; the host SHALL open the stream with the settings of that profile and SHALL upgrade a stream to TLS with the settings of the profile it was opened with. A proxy SHALL NOT be a host setting: the net module's coroutine decides it per profile.

#### Scenario: Two backends, two profiles
- GIVEN a configuration whose profile 0 trusts the system roots and profile 1 a private CA
- WHEN one coroutine connects with profile 0 and another with profile 1
- THEN each stream is verified against the trust of its own profile

### Requirement: A TLS session names its target and its protocols

A TLS upgrade SHALL ask the stream, the name the server's certificate must carry and the application protocols offered through ALPN; an implicit TLS endpoint SHALL carry its ALPN protocols beside its host, which is the certificate name. The host SHALL verify the asked name, never the one it connected to, and SHALL offer the asked protocols, none skipping ALPN. A host unable to verify the asked name SHALL fail the request.

#### Scenario: An upgrade through a proxy
- GIVEN the net module opening an implicit TLS session to `imap.example.org` through an HTTP CONNECT proxy
- WHEN its coroutine connects to the proxy in TCP, tunnels, then upgrades
- THEN the upgrade asks `imap.example.org` and the session's ALPN protocols, so the host never verifies the proxy's name

#### Scenario: One host for several protocols
- GIVEN a host shared by coroutines of two protocols
- WHEN each opens a TLS session
- THEN each request carries its own ALPN protocols, and the host offers those of the session that asked

## REMOVED Requirements

None.
