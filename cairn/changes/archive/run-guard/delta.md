---
cairn: delta
change: run-guard
---

The requirement below goes to cairn/spec/buffers.md, beside "Unread bytes survive the coroutine": the buffer outliving the pump is what a run dropped mid-command leaves out of step.

## ADDED Requirements

### Requirement: A run dropped mid-command is told

`RunGuard` SHALL let an async host tell that a run did not complete: `RunGuard::arm` SHALL set a flag the host keeps beside its stream, and only `RunGuard::disarm` SHALL clear it, so a guard dropped still armed, with the future holding it, or leaked with it, leaves the flag set. Arming over a flag already set SHALL be refused with `RunDropped`, the stream being out of step, so the host fails its next command as a lost connection instead of reading the reply of the dropped one as its own. The guard SHALL be optional, and SHALL need no lock, no atomic and no allocation.

#### Scenario: A command timed out by the host
- GIVEN an async host holding a `RunGuard` across each run, and a command whose reply has not come
- WHEN the host drops the future of that run, then the reply comes, then it runs another command
- THEN the second run is refused with `RunDropped` before anything is written or read

#### Scenario: A run completed
- GIVEN an async host holding a `RunGuard` across each run
- WHEN a run completes and its guard is disarmed
- THEN the next run is armed and runs

## MODIFIED Requirements

None.

## REMOVED Requirements

None.
