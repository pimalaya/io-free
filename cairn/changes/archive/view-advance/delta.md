---
cairn: delta
change: view-advance
---

## ADDED Requirements

### Requirement: A view advances as it consumes

`ReadView::data` SHALL show the unread bytes the view has not consumed yet, so consuming moves its start. Consuming past the end SHALL saturate.

#### Scenario: Several messages in one view
- GIVEN a view holding two whole messages and the start of a third
- WHEN the closure consumes the first message, then the second
- THEN `data` starts at the second message, then at the third, and the host keeps the third for the next read

## MODIFIED Requirements

## REMOVED Requirements
