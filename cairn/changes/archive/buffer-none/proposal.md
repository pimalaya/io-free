---
cairn: change
id: buffer-none
status: landed
created: 2026-12-06
---

# No buffer for a vocabulary that never reads

## Why

`Pump::new` takes a `HostBuffers` whatever the vocabulary, and src/buffer.rs offers `ReadBuffer` and `ReadBuffers` only. A pump whose vocabulary has no read request (HTTP exchanges answered by a layer, files, a clock, programs) therefore gets a buffer no byte ever reaches: the audit of 2026-12-06 counted twenty sites of the family outside tests building `ReadBuffer::new(1, 1)` for it, one heap allocation per pump, and a line that reads as a real buffer of one byte.

## What

- `buffer::ReadBufferNone`, a `HostBuffers` holding only the count a `ReadView` borrows. It allocates nothing. `view` lends an empty view of a stream that did not end, so a peek sees no byte; `spare` fails with `ReadBufferFull(0)`, so a vocabulary that reads, run over it by mistake, fails its read as a full buffer; `filled`, `consume` and `remove` do nothing. It is built with `ReadBufferNone::default()`.
- Docs: the type, the buffers paragraph of the src/lib.rs header, cairn/spec/buffers.md.

The name follows the module: `ReadBuffer` for one stream, `ReadBuffers` for several, `ReadBufferNone` for none, the qualifier last as in `ReadBufferFull`.

`ReadBuffers::new(0, 0)` already allocates nothing until a stream is first looked at, but a peek or a wait makes it allocate a buffer for the handle, and the line says nothing of the intent.

The driver, the pump and the macros are untouched: no `unsafe` moves, so the Miri rule does not apply.

## Consumers

Additive: no consumer has to change. The sites building a dummy `ReadBuffer::new(1, 1)` can pass `ReadBufferNone::default()` once this is pushed and their pins re-locked: io-http (src/client.rs, src/layer.rs, src/coroutine.rs, src/rfc8615/well_known.rs, examples/tokio_client.rs), io-maildir and io-vdir (src/client.rs, src/coroutine/script.rs), io-smtp (src/pim.rs), io-oauth (src/client.rs, src/script.rs), io-gmail, io-gcal, io-gpeople, io-gtasks and io-msgraph (src/script.rs, and the example in each src/lib.rs header), Himalaya (src/http.rs, src/maildir/host.rs).
