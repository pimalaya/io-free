---
cairn: spec
capability: driver
status: current
---

# Driver

How a coroutine, a plain future over a vocabulary, runs with no runtime: the driver polls it once per resume, and its requests and replies cross a slot the waker leads to. Only replies borrow, so no lifetime of a request is ever erased. Every `unsafe` of the crate lives here.

### Requirement: One request in flight, one reply read

A resume SHALL poll the future once. A future pending SHALL have put exactly one request in the slot, handed to the host until the next resume. A reply handed to a resume SHALL be read during that poll by the request that asked it.

#### Scenario: A read answered
- GIVEN a coroutine awaiting a read
- WHEN the host fills its buffer and resumes
- THEN the read's closure sees the bytes during that resume, and the coroutine runs to its next request

### Requirement: Requests own their data, replies borrow

A request SHALL own its data and outlive nothing of the coroutine, so the host MAY keep it as long as it likes. A reply MAY borrow the host's buffers and SHALL NOT outlive the closure seeing it.

#### Scenario: A request abandoned within its poll
- GIVEN a coroutine polling a request that carries a buffer once, then dropping or leaking it within the same poll
- WHEN the host receives the request
- THEN it reads the bytes the coroutine put in it, never freed memory

### Requirement: Misuse panics, never corrupts

Only the driver SHALL build a waker leading to a slot, valid for its own poll only: a clone SHALL lead nowhere, and only the driver's own context SHALL open the slot. Misuse reachable from safe code SHALL panic: a foreign future pending without a request, a request polled outside a driver or through another vocabulary, two requests in flight, a reply never read, a resume without a reply, a reply of another kind, a coroutine completing with a request in flight. Nothing of a slot SHALL be read as a given vocabulary's before its header, whose layout no vocabulary changes, proves it is one.

#### Scenario: A cloned waker kept past the poll
- GIVEN a coroutine handing out a clone of its waker
- WHEN a request is polled with that clone after the driver returned
- THEN it panics with "polled outside a Driver", and no freed memory is read

#### Scenario: The waker lent to other threads
- GIVEN a coroutine lending its waker to two threads during one poll
- WHEN each polls a request with a context of its own
- THEN both panic with "polled outside a Driver", and no data race occurs

#### Scenario: A request of a vocabulary aligned wider
- GIVEN a pump over one vocabulary, and a coroutine asking a request of another whose replies are aligned wider
- WHEN the pump resumes it
- THEN it panics with "polled by another vocabulary", and Miri reports no misaligned access

#### Scenario: The header read while the slot is written
- GIVEN a coroutine lending its waker to a thread that polls requests with it in a loop
- WHEN the coroutine's own context writes a request in the slot meanwhile
- THEN the thread's polls panic with "polled outside a Driver", no data race occurs, and only the driver's request reaches the host

### Requirement: One answer per request

`Pump::resume` SHALL return `PumpState::Yielded` holding each request and the `Answer` answering it, the only means to answer, and `PumpState::Complete` holding the coroutine's output once it completed; resuming a completed coroutine SHALL panic. Answering SHALL consume the answer, so a request gets one answer at most. A host MAY keep a request and answer it later: `Pump::answer` SHALL give the answer of the last request while it is unanswered, and none before the first request, once answered or once the coroutine completed. A request left unanswered SHALL make the next resume panic.

#### Scenario: A request dropped unanswered
- GIVEN a host dropping the answer of a read
- WHEN it resumes the pump
- THEN the resume panics with "resumed without a reply"

#### Scenario: A request kept and answered later
- GIVEN a host dropping the answer of a wait and resuming other pumps meanwhile
- WHEN it takes the answer back with `Pump::answer` and answers
- THEN the coroutine gets the reply, and `Pump::answer` gives none until the next request

#### Scenario: A completed coroutine resumed
- GIVEN a pump whose coroutine completed, its output taken from `PumpState::Complete`
- WHEN it is resumed again
- THEN it panics with "resumed after completion"

### Requirement: The driver and the pump allocate nothing

Driving a request through the driver and the pump SHALL allocate nothing once the host's buffers exist, whatever the request, a peek, a lent read, a viewed answer and a refusal included: what a request carries is its own crate's allocation. A layer SHALL allocate nothing of its own as it forwards, `forward::copy` copying into the layer's buffer.

#### Scenario: A thousand exchanges
- GIVEN a coroutine asking a test read, a peek and a test clock a thousand times each, directly or through a layer
- WHEN its host answers each request
- THEN nothing is allocated once the buffers exist

