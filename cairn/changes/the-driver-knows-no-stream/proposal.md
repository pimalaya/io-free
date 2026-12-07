---
cairn: change
id: the-driver-knows-no-stream
status: active
created: 2026-12-07
---

# The driver knows no stream

## Why

src/driver.rs is meant as the generic future-to-coroutine adapter, the home of every `unsafe` of the crate, yet it carries stream semantics (owner's review of 2026-12-07, point 1): `CoroutineState::Peeking(Handle)` and `PeekingOr(Handle, fn(Handle) -> Y)`, four stream states of seven in `SlotState` (`Peeked`, `PeekedOr`, `Lent(ReadView)`, `Unread(Handle, ReadView)`), `Driver::lend` and `Driver::wake` with a second `relife` in `lend_view`, `read_of` requiring `V: Yields<NetRead>`, the cold `unanswered` building a wait's reply, and the `Peek` and `PeekOrRead` futures. Only the pump uses them (and tests/soundness.rs). They came from cairn/log/2026-12-03-buffer-peek.md (no host sees a peek, no vocabulary declares one) and cairn/log/2026-12-04-peek-or-read.md (peek or read in one request, the read built by a function so the state stays small).

## The constraints

1. No host ever sees a peek; a peek-or-read reaches the host as a plain `NetRead`, exactly as now.
2. No vocabulary declares a peek by hand, and a peek works over any vocabulary, one without a read included (tests/api.rs peeks over a clock-and-program vocabulary on `ReadBufferNone`).
3. Target: the driver keeps `Yielded` and `Complete`; `SlotState` shrinks to `Empty`, `Asked`, `Answered`; one `relife`; `lend`, `wake`, `lend_view`, `read_of` and `unanswered` go; the pump builds every reply itself and resumes the driver with it.
4. Gate: no measured case regresses by more than 5 % in instructions.

## Where a peek travels

A peek has to leave the coroutine through the slot, so it needs a place in some type the slot carries out. Three places exist.

### In the vocabulary's request sum (the review's lead, rejected)

`NetPeek` and `NetPeekOrRead` as requests `vocab!` adds to every vocabulary's `Yield` (hidden variants, or in the `Net` group's `NetYield`). Constraint 2 rules out the group alone: io-smtp's server vocabulary, tests/run.rs and every vocabulary listing `NetRead` as an entry have no group, and a clock vocabulary has no read at all. Added to every `Yield`, the hidden variants reach every host's type: each host matching its request sum exhaustively (every test host of io-free, pimalaya-stream's `NetHost::answer` on `NetYield`, pimalaya-tests' scripted host, the scripted hosts of io-imap, io-smtp, io-managesieve and io-http, the applications) stops compiling, and the arm it gains, `_ => unreachable!()`, also swallows every request a vocabulary adds later, which the compiler flagged until now. A host sees no peek at run time but sees one in every match it writes: constraint 1 broken in its spirit, and a family-wide break that buys nothing.

### In the driver's state (today)

`CoroutineState::Peeking` and `PeekingOr`, the coupling this change removes.

### Beside the vocabulary's request, in a sum of its own (this change)

What the slot carries out is `vocab::Ask<Y>`: `Yield(Y)`, a request of the vocabulary; `Peek(Handle)`; `PeekOrRead(Handle)`. The driver moves it from the coroutine to the pump without looking inside: it names no handle, no view, no read. Hosts never see it: the pump hands them `Y` alone, so their matches do not change. The review's rejected `Peeking { handle, or }` variant kept the coupling in the driver; `Ask` moves it out.

Replies all travel as the vocabulary's `Output`, through the one `relife`:

- A peek's view: `vocab!` adds a hidden variant to every output sum, `__Lent(ReadView<'a>)`, beside the `__Never` it already holds. Hosts build output sums and never match them whole, so nothing of theirs changes; a host building `__Lent` for a request gets "reply of another kind", as a view lent to a request does today.
- A peek-or-read: the lent view as a peek's, or the host's reply to the read.
- A wait answered from unread bytes: the pump builds it with the request's `Request::wake`, through a hook `vocab!` generates (`Vocab::wake(&request, handle, view)`), instead of the leaf future building it in the cold `unanswered`.
- The read a peek-or-read falls back on: built by a hook `vocab!` generates (`Vocab::read(handle)`), from `Request::reads`, which `NetRead` alone implements, instead of the function pointer `PeekingOr` carries. A vocabulary without a read never asks a peek-or-read (`Io::read_until` needs `Yields<NetRead>`).

So the hooks are four generated `Vocab` methods (`wake`, `read`, `lend`, `lent`) and one `Request` hook (`reads`), beside `unread_handles` and `refuse`.

### What moves

- driver.rs: `CoroutineState { Yielded(Y), Complete(R) }`, `SlotState { Empty, Asked(Ask<V::Yield>), Answered(V::Output<'static>) }`, `Driver::resume` only, one `relife`. `Yielding` asks `Ask::Yield`; `Asking`, a generic leaf future, asks any `Ask` the pump answers and hands the whole output to its closure. `Peek`, `PeekOrRead`, `read_of`, `unanswered`, `lend`, `wake`, `lend_view` go.
- vocab.rs: `Ask`, `Request::reads`, the four `Vocab` hooks, their generation and the hidden `__Lent` output.
- io.rs: `Io::peek` and the first step of `Io::read_until` are `Asking` futures whose closures take the view out of the output (`Vocab::lent`), a peek-or-read taking the read's reply otherwise.
- pump.rs: matches `Ask`; a peek resumes with `Vocab::lend(view)`, a wait with `Vocab::wake`, a peek-or-read on an empty buffer hands the host `Vocab::read(handle)`.

### The unsafe surface

Before: two `relife` calls (a reply, a view), a slot of seven states whose misuse arms the leaf futures and `poll` sort (`Lent` handed to a request, `Answered` to a peek, `Unread` to a peek or a peek-or-read), `unanswered` building a reply from a relifed view. After: one `relife`, of a reply; a slot of three states; every misuse a reply of another kind (`Yields::unwrap` or `Vocab::lent` refusing it) or a missing reply. The views lent by the pump are inside replies, so they are erased and bounded the same way as a read's, with no second path. tests/soundness.rs keeps a test per misuse; the ones driving `lend` and `wake` by hand hand the same replies through `Driver::resume`.

### Risks

- Size and moves: `Ask<Y>` wraps every request. When `Y`'s tag leaves room (a niche), `Ask` costs no byte; otherwise one word. Every request is moved once more into `Ask::Yield`; the measurement decides.
- A peek now goes through `V::Output`: a vocabulary's output sum is often larger than a view, so a lent view moves more bytes than today's `Lent(view)`.
- Breaking: `CoroutineState` loses two variants and its `Yielded` carries `Ask<Y>` for the driver; `Driver::lend`, `Driver::wake`, `driver::Peek`, `driver::PeekOrRead` go; `Vocab` gains four required methods and `Request` one defaulted hook. `vocab!` generates them, so no vocabulary changes; only a hand-written `Vocab` would, and the family has none. Only the pump and tests/soundness.rs use the driver's API in the family.

## Measured

The prototype is prototype.diff in this folder, against the tree with cairn/changes/archive/pump-out-of-step (in its first form, `Pump::new` setting the mark, replaced the same day by the mark on drop; both sides of the table carry the same form, so the comparison holds) and cairn/changes/archive/tls-accept landed; it was written and built on a copy of the tree (target/bench/proto-io-free), never in src/. The harness is bench/ in this folder: a release binary (`lto = "fat"`, `codegen-units = 1`) depending on io-free through a symlink flipped between the baseline copy and the prototype, each built in its own target directory so the dependency path, and so the symbol hashes, stay the same; io-smtp is taken by path with io-free patched to the same symlink. Each mode runs one coroutine asking N requests of a host answering at once, over `App { Net(group io_free::net_group) }`; the cost per iteration is the difference of `perf stat -e instructions:u` at two counts (100 000 and 300 000), pinned to core 12. Two builds of the baseline are byte-identical and agree within one instruction (A/A). The figures differ from cairn/log/2026-12-04-peek-or-read.md, whose harness is gone: only the before and after of this table compare.

| Case | Before | After, first form | After, answered in place | Change |
| --- | --- | --- | --- | --- |
| `Io::peek` | 237 | 264 | 260 | +9.7 % |
| `read_until` of one byte, empty buffer | 448 | 442 | 442 | -1.3 % |
| `Io::read` | 364 | 368 | 366 | +0.5 % |
| `Io::write` (6 bytes) | 509 | 523 | 522 | +2.6 % |
| io-smtp `smtp_noop` | 1 731 | 1 706 | 1 697 | -2.0 % |

The first form kept the pump's round trip through `Pending` for a peek and a wake, `Pending::Unread` holding the request; the second answers both in place, in the resume loop, and drops three `Pending` variants. The plain peek stays at +9.7 % (237 to 260 at 1 and 3 million peeks alike). Sizes do not explain it: `Ask<AppYield>` is 64 bytes, as `AppYield` (the handles fit in its tag's niche). The view now travels as the output sum (40 bytes for this vocabulary, against the 32 of `Lent(ReadView)`), built by `Vocab::lend`, relifed, moved into the slot, taken out, then matched twice (the slot's `Answered`, then the hidden `__Lent`), where the old `Peek` future matched `Lent` once. A peek-or-read gains from the read built inline instead of through a function pointer, which is why `read_until` and NOOP get cheaper.

## Decision

The gate fails: `Io::peek` regresses by 9.7 %, past 5 %. The prototype was built and run through the five harness modes only (each unwraps its replies, so peeks, peek-or-reads, reads and writes flowed as before); it was not run against the suite nor Miri, and the soundness tests driving `lend` and `wake` were not rewritten. The current design stays: the driver keeps `Peeking` and `PeekingOr`, `lend` and `wake`. This change stays active, not landed. Nothing of src/ moved, so there was nothing to revert.

What would let it land, for the owner to weigh: the cost lands on plain peeks only (a forwarded read, `Io::tls_upgrade`, io-imap's IDLE drain, io-managesieve's drains), while every reply loop (`read_until`, the NOOP) gets cheaper; a gate on the protocol figures rather than the core's peek would pass. Making the peek cheaper inside the target means a reply that is not the output sum, which is the `Lent` state again.
