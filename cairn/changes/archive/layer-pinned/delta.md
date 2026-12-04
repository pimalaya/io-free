---
cairn: delta
change: layer-pinned
---

## ADDED Requirements

### Requirement: A layer takes its coroutine pinned

The crate SHALL document a layer as taking its inner coroutine pinned by its caller, `Pin<&mut F>`, and handing it to its pump as is, so that each level costs its own pump, forward and buffer and no copy of the coroutine below. Every layer the crate shows SHALL take this shape.

#### Scenario: Two layers over a large coroutine
- GIVEN a coroutine holding 4 KiB across its requests
- WHEN two layers forwarding everything run it, each given the level below pinned
- THEN each layer's future stays under 1 KiB, and the coroutine completes as if driven directly

## MODIFIED Requirements

## REMOVED Requirements
