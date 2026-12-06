---
cairn: change
id: run-guard
status: landed
created: 2026-12-06
---

# A guard for a run dropped mid-command

## Why

The audit of 2026-12-06 found that an async host dropping the future of a client's `run` in the middle of a command (a timeout, a select) leaves the command's reply half read or unread on the stream, and its buffer outliving the pump: the next command reads that reply as its own. Nothing tells the host.

## What

A `run` module holding a small optional helper, outside the driver, the pump and the macros:

- `RunGuard`, which a host arms over a flag it keeps beside its stream when a run starts, and disarms when the run completes. Arming sets the flag and only disarming clears it, so a guard dropped still armed, with the future holding it, leaves the flag set; so does a future leaked.
- `RunGuard::arm` refuses with `RunDropped` when the flag is set already: checking and arming are one call, and the host returns that refusal as a lost connection.
- `RunDropped`, a hand-written error for the host to wrap in its own.

The flag is a plain `bool` the host owns, borrowed for the run like the buffer it lends its pump: no lock, no atomic, no allocation, and the run's future stays `Send`. A host that reconnects clears it with its new stream.

## Consumers

No consumer has to change: the helper is optional. Every async host of the family gains from holding one across `run` (the Tokio clients of the io-imap, io-smtp and io-http examples and tests, and applications driving `XClientAsync` implementations), and each protocol crate's async trait documentation says so in one sentence.
