---
cairn: spec
capability: vocabulary
status: current
---

# Vocabulary

How an application declares the requests its host answers, and how coroutines and layers ask them.

### Requirement: One vocabulary per application

`vocab!` SHALL generate a vocabulary, the sum of what its requests yield (`Yield`) and the sum of what the host replies with (`Output`), and implement `Yields` for each request. A request SHALL name what it yields `Params` and what the host replies with `Output`; `Io::r#yield` SHALL yield a request generically, returning a `Yielding` future; the object answering a request SHALL be an `Answer`, answering through `reply`. Coroutines SHALL bound their vocabulary by the requests they ask, never by a concrete vocabulary, so one coroutine runs under any vocabulary holding them. Each vocabulary a coroutine runs over compiles a copy of it in the crate picking the vocabulary, so a binary SHOULD drive a protocol over one vocabulary: when it already drives the protocol over the protocol's own vocabulary, it SHOULD run it there inside a layer forwarding into the application's, rather than over the application's vocabulary as well.

#### Scenario: Two protocols, one host
- GIVEN an application whose vocabulary holds the network requests and a program run
- WHEN coroutines of two protocols run over it
- THEN one host answers both, in one match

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
