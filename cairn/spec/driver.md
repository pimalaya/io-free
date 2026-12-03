---
cairn: spec
capability: driver
status: current
---

# Driver

How a coroutine, a plain future over a vocabulary, runs with no runtime: the driver polls it once per resume, and its requests and replies cross a slot the waker leads to. Every `unsafe` of the crate lives here.

### Requirement: One request in flight, one reply read

A resume SHALL poll the future once. A future pending SHALL have put exactly one request in the slot, handed to the host until the next resume. A reply handed to a resume SHALL be read during that poll by the request that asked it.

#### Scenario: A read answered
- GIVEN a coroutine awaiting a read
- WHEN the host fills its buffer and resumes
- THEN the read's closure sees the bytes during that resume, and the coroutine runs to its next request

### Requirement: Borrowing without copying

A request MAY borrow the coroutine's data and SHALL stay valid until the next resume. A reply MAY borrow the host's buffers and SHALL NOT outlive the closure seeing it.

#### Scenario: A message written without a copy
- GIVEN a coroutine writing pieces of a message it holds
- WHEN the host receives the write request
- THEN the pieces are the coroutine's own bytes, and the host cannot resume while it holds them

### Requirement: Misuse panics, never corrupts

Only the driver SHALL build a waker leading to a slot, valid for its own poll only: a clone SHALL lead nowhere, and only the driver's own context SHALL open the slot. Misuse reachable from safe code SHALL panic: a foreign future pending without a request, a request polled outside a driver or through another vocabulary, two requests in flight, a reply never read, a resume without a reply, a reply of another kind, a coroutine completing with a request in flight.

#### Scenario: A cloned waker kept past the poll
- GIVEN a coroutine handing out a clone of its waker
- WHEN a request is polled with that clone after the driver returned
- THEN it panics with "polled outside a Driver", and no freed memory is read

#### Scenario: The waker lent to other threads
- GIVEN a coroutine lending its waker to two threads during one poll
- WHEN each polls a request with a context of its own
- THEN both panic with "polled outside a Driver", and no data race occurs
