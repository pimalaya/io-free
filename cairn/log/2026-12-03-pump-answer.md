---
cairn: log
change: pump-answer
landed: 2026-12-03
---

# One way to answer

The pump had two answering APIs: its own `answer`, `spare`, `filled` and `fail` after `resume`, and the `Answer` returned by `step`. The pump's methods let a host answer twice or answer nothing asked. `Pump::resume` now returns each request with its `Answer`, every answering method consuming it, and `Answer` is `#[must_use]`; `step` and the pump's answering methods are gone, `output` and `buffers` stay.

io-smtp, its doc examples, examples, send-backends and fuzz targets moved to `while let Some((ask, answer)) = pump.resume()`.

Capabilities moved: driver (one answer per request).
