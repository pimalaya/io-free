---
cairn: change
id: pump-answer
status: landed
created: 2026-12-03
---

# One way to answer

The pump offered two ways to answer a request: `resume` then `answer`, `spare`, `filled` or `fail` on the pump, or `step` returning the request with an `Answer` carrying the same methods. Two APIs for one job, and the pump's own methods let a host answer twice (the second silently replacing the first) or answer when nothing was asked.

`Pump::resume` now returns each request with its `Answer`, the only way to answer it: every answering method consumes the answer, so a request gets one answer at most, and `Answer` is `#[must_use]`, dropping it unanswered making the next resume panic as before. The pump keeps `output` and `buffers`. Hosts move from `while let Some(ask) = pump.resume()` and `pump.answer(…)` to `while let Some((ask, answer)) = pump.resume()` and `answer.reply(…)`. Consumers move: io-smtp, its examples, doc examples, send-backends and its fuzz targets.
