---
cairn: log
change: extraction
landed: 2026-12-03
---

# Extract the coroutine core from io-smtp

The flat I/O core was born inside io-smtp, on its flat-io branch, during the feasibility study recorded in io-smtp's cairn/changes/flat-io-feasibility. Once the design settled (yielded requests only, layers as nested pumps, no lowering and no box), every part not tied to SMTP moved here, so the other protocol crates can be written on it: the requests and vocabularies, the driver and its slot, the pump, the bounded host buffers and the forwarding of layers. io-smtp keeps its own vocabulary and capability traits and depends on this crate.

Two soundness holes reachable from safe code were found and closed before the move, both reproduced in tests/soundness.rs and confirmed by Miri: a clone of the waker kept past the poll, and the waker lent to other threads during one poll. The spec was seeded from the code as it landed, the crate having no history to state a delta against.

Capabilities moved: driver, vocabulary and buffers, all new.
