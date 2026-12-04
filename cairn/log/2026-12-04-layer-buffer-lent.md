---
cairn: log
change: layer-buffer-lent
landed: 2026-12-04
---

# A layer's buffer lives as long as its stream

A forwarded read moves the bytes read below into the layer's buffer, so a layer whose pump owned its buffer dropped the bytes its coroutine left unread when it completed, and the next coroutine on the stream waited on the peer for bytes already received. Nothing in the code changed: the spec now requires a layer's buffer to live as long as its stream, lent to each pump with `&mut`, and src/lib.rs, `Pump::new` and the forwarded read say so.

The core's `relay!` test layer and soundness relay, and io-smtp's soundness relay, now lend their buffer. A new test runs two layers in turn over one lent buffer and two lines brought by one read; the same over owned buffers reads again below and fails on EOF. The IMAP port runs no layer and did not move.

Capabilities moved: buffers (a layer's buffer lives as long as its stream).
