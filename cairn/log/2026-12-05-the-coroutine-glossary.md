---
cairn: log
change: the-coroutine-glossary
landed: 2026-12-05
---

# The coroutine glossary

Landed on the `coroutine-v2` branch. The request words follow std's coroutines: `Request::Params` and `Request::Output`, `Vocab::Yield` and `Vocab::Output`, `Io::r#yield` returning `Yielding`; `Answer` and `Answer::reply` stay. `Pump::resume` returns `PumpState::{Yielded { request, answer }, Complete(output)}`, `Pump::output` is gone, and resuming a completed coroutine panics.

Capabilities moved: vocabulary (the names), driver (one answer per request).
