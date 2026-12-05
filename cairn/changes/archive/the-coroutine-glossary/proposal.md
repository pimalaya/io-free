---
cairn: change
id: the-coroutine-glossary
status: landed
created: 2026-12-05
---

# The coroutine glossary

## Why

One word named several things: `Ask` was a request's input type, `Io`'s generic method and the future it returned; `Reply` was a request's output type and a vocabulary's sum of them, beside `Answer`, the object answering. The pump returned an anonymous tuple, then the output through a second call that could be made too early. The owner settled the words on 2026-12-05, after std's coroutines (yield, resume, complete) and the family's `Params` suffix.

## What

- `Request::Ask` becomes `Request::Params`, `Request::Reply<'a>` becomes `Request::Output<'a>`; `Vocab::Reply<'a>` becomes `Vocab::Output<'a>`, and a vocabulary's sums are written `AppYield` and `AppOutput`. `Vocab::Yield`, `Yields<Q>`, `Answer` and `Answer::reply` keep their names.
- `Io::ask` becomes `Io::r#yield`, as a std coroutine writes `yield`, and its future `driver::Ask` becomes `driver::Yielding`.
- `Pump::resume` returns `PumpState`: `Yielded { request, answer }` or `Complete(output)`. `Pump::output` goes; resuming a completed coroutine panics.
- A group macro's `@reply` arm becomes `@output`.

Breaking for every consumer: io-smtp, io-pim, pimalaya-stream and Himalaya follow on their `coroutine-v2` branches (io-pim on its master). io-imap, io-maildir, io-jmap and io-http do not use io-free yet.
