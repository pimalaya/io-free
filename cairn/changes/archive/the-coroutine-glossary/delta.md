---
cairn: delta
change: the-coroutine-glossary
---

## ADDED Requirements

### Requirement: One name per thing

A request SHALL name what it yields `Params` and what the host replies with `Output`; a vocabulary SHALL name its sums `Yield` and `Output`; `Io::r#yield` SHALL yield a request generically, returning a `Yielding` future; the object answering a request SHALL be an `Answer`, answering through `reply`.

#### Scenario: A host loop
- GIVEN a vocabulary `App` with a program run
- WHEN a host answers it
- THEN it matches `PumpState::Yielded { request: AppYield::Exec(command), answer }` and replies `answer.reply(AppOutput::Exec(output))`

## MODIFIED Requirements

### Requirement: One answer per request

`Pump::resume` SHALL return `PumpState::Yielded` holding each request and the `Answer` answering it, the only means to answer, and `PumpState::Complete` holding the coroutine's output once it completed; resuming a completed coroutine SHALL panic. Answering SHALL consume the answer, so a request gets one answer at most. A host MAY keep a request and answer it later: `Pump::answer` SHALL give the answer of the last request while it is unanswered, and none before the first request, once answered or once the coroutine completed. A request left unanswered SHALL make the next resume panic.

#### Scenario: A completed coroutine resumed
- GIVEN a pump whose coroutine completed, its output taken from `PumpState::Complete`
- WHEN it is resumed again
- THEN it panics with "resumed after completion"
