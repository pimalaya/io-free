---
cairn: change
id: layer-buffer-lent
status: landed
created: 2026-12-04
---

# A layer's buffer lives as long as its stream

A forwarded read moves the bytes read below up into the layer's buffer and consumes them below, so the layer's buffer becomes the only holder of the stream's unread bytes. A layer built once per coroutine over a `ReadBuffer` its pump owns drops whatever its coroutine left unread when it completes: an IMAP untagged `EXISTS` riding after a tagged `OK`, or the start of the next SMTP reply, is lost, and the next coroutine waits on a silent peer. The spec said a host's buffer outlives the coroutine, but nothing said so of a layer's, and the core's `relay!` test layer and the soundness relays of the core and io-smtp all owned their buffer. Found by the night audit of 2026-12-03 (nesting angle).

A layer's buffer for a stream now SHALL live as long as the stream, lent to each pump with `&mut` through the existing `impl HostBuffers for &mut B`, like the host's. The src/lib.rs Layers section, `Pump::new` and the forwarded read's docs say so; the test layers of the core and io-smtp lend their buffer. No API moves: a layer can already lend its buffer, and `Pump::into_buffers` was left out since lending covers it.

Consumers: io-smtp's soundness relay lends its buffer (tests only); its client and hosts already lend theirs. The IMAP port runs no layer and does not move.
