---
cairn: delta
change: slot-header
---

## ADDED Requirements

## MODIFIED Requirements

### Requirement: Misuse panics, never corrupts

Only the driver SHALL build a waker leading to a slot, valid for its own poll only: a clone SHALL lead nowhere, and only the driver's own context SHALL open the slot. Misuse reachable from safe code SHALL panic: a foreign future pending without a request, a request polled outside a driver or through another vocabulary, two requests in flight, a reply never read, a resume without a reply, a reply of another kind, a coroutine completing with a request in flight. Nothing of a slot SHALL be read as a given vocabulary's before its header, whose layout no vocabulary changes, proves it is one.

#### Scenario: A request of a vocabulary aligned wider
- GIVEN a pump over one vocabulary, and a coroutine asking a request of another whose replies are aligned wider
- WHEN the pump resumes it
- THEN it panics with "polled by another vocabulary", and Miri reports no misaligned access

#### Scenario: The header read while the slot is written
- GIVEN a coroutine lending its waker to a thread that polls requests with it in a loop
- WHEN the coroutine's own context writes a request in the slot meanwhile
- THEN the thread's polls panic with "polled outside a Driver", no data race occurs, and only the driver's request reaches the host

## REMOVED Requirements
