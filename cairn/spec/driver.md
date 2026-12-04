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

A request SHALL own its data and outlive nothing of the coroutine, so the host MAY keep it as long as it likes. A write SHALL carry at most `WRITE_CHUNK` bytes, larger writes being split into several requests. A reply MAY borrow the host's buffers and SHALL NOT outlive the closure seeing it.

#### Scenario: A large message written
- GIVEN a coroutine writing a message larger than `WRITE_CHUNK`
- WHEN the host answers each write
- THEN it receives the message in chunks of at most `WRITE_CHUNK` bytes, and no more than one chunk is copied at a time

#### Scenario: A request abandoned within its poll
- GIVEN a coroutine polling a write once, then dropping or leaking it and its buffer within the same poll
- WHEN the host receives the request
- THEN it reads the bytes the coroutine wrote, never freed memory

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

`Pump::resume` SHALL return each request with the `Answer` answering it, the only means to answer. Answering SHALL consume the answer, so a request gets one answer at most. A request left unanswered SHALL make the next resume panic.

#### Scenario: A request dropped unanswered
- GIVEN a host dropping the answer of a read
- WHEN it resumes the pump
- THEN the resume panics with "resumed without a reply"
