---
cairn: delta
change: the-driver-knows-no-stream
---

The change would move code, not behaviour: the specs name no state of the driver, a peek would still never reach the host, a peek-or-read would still reach it as a read, and every misuse would still panic, as a reply of another kind or a missing reply. Nothing would fold.

## ADDED Requirements

## MODIFIED Requirements

## REMOVED Requirements
