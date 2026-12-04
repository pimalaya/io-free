---
cairn: delta
change: one-copy-per-vocabulary
---

## ADDED Requirements

## MODIFIED Requirements

### Requirement: One vocabulary per application

`vocab!` SHALL generate a vocabulary, the sum of its requests and the sum of their replies, and implement `Yields` for each request. Coroutines SHALL bound their vocabulary by the requests they ask, never by a concrete vocabulary, so one coroutine runs under any vocabulary holding them. Each vocabulary a coroutine runs over compiles a copy of it in the crate picking the vocabulary, so a binary SHOULD drive a protocol over one vocabulary: when it already drives the protocol over the protocol's own vocabulary, it SHOULD run it there inside a layer forwarding into the application's, rather than over the application's vocabulary as well.

#### Scenario: Two protocols, one host
- GIVEN an application whose vocabulary holds the network requests and a program run
- WHEN coroutines of two protocols run over it
- THEN one host answers both, in one match

#### Scenario: A protocol already driven over its own vocabulary
- GIVEN a binary driving a protocol over the protocol's own vocabulary (through its blocking client, say)
- WHEN it needs the same session under its own vocabulary
- THEN it runs the session over the protocol's vocabulary inside a layer forwarding into its own, and the session's code is compiled once

## REMOVED Requirements
