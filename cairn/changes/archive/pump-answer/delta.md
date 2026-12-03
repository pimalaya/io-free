---
cairn: delta
change: pump-answer
---

## ADDED Requirements

### Requirement: One answer per request

`Pump::resume` SHALL return each request with the `Answer` answering it, the only means to answer. Answering SHALL consume the answer, so a request gets one answer at most. A request left unanswered SHALL make the next resume panic.

#### Scenario: A request dropped unanswered
- GIVEN a host dropping the answer of a read
- WHEN it resumes the pump
- THEN the resume panics with "resumed without a reply"

## MODIFIED Requirements

## REMOVED Requirements
