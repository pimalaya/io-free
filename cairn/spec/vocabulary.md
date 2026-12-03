---
cairn: spec
capability: vocabulary
status: current
---

# Vocabulary

How an application declares the requests its host answers, and how coroutines and layers ask them.

### Requirement: One vocabulary per application

`vocab!` SHALL generate a vocabulary, the sum of its requests and the sum of their replies, and implement `Yields` for each request. Coroutines SHALL bound their vocabulary by the requests they ask, never by a concrete vocabulary, so one coroutine runs under any vocabulary holding them.

#### Scenario: Two protocols, one host
- GIVEN an application whose vocabulary holds the network requests and a program run
- WHEN coroutines of two protocols run over it
- THEN one host answers both, in one match

### Requirement: Groups and capabilities

An entry written `Name(group path)` SHALL embed a whole group of requests in one variant, so a host shared by every application can answer it. `capability!` SHALL declare a trait whose bounds depend on a cfg, every type having it when the cfg is off.

#### Scenario: A network host shared by applications
- GIVEN a vocabulary embedding the network group
- WHEN a coroutine asks a network request
- THEN the host receives the group's own sum in one variant

### Requirement: Layers forward what they leave alone

For a vocabulary without groups, `vocab!` SHALL generate a `forward` method on the request sum, asking the request one level down and handing the reply, error included, to the layer's own pump. It SHALL hold entries gated by `#[cfg]`, and stay uncallable, not broken, when a request lacks `Forward`. A forwarded read SHALL copy what the layer's buffer has room for and leave the rest below, and SHALL answer `NetError::BufferFull` to the inner read when the layer's buffer is full. A forwarded close SHALL forget the layer's buffer for that stream. `forward` SHALL NOT fail.

#### Scenario: A layer over a session
- GIVEN a layer running a coroutine in its own pump over a vocabulary with a gated entry
- WHEN it forwards every request
- THEN the coroutine completes as if driven directly

#### Scenario: A layer's buffer full
- GIVEN a layer whose buffer for a stream reached its limit
- WHEN it forwards the inner coroutine's read
- THEN the inner coroutine gets `NetError::BufferFull`, and the bytes below stay unread
