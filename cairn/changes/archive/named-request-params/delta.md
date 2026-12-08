---
cairn: delta
change: named-request-params
---

# Delta

## ADDED Requirements

### Requirement: A request names what it asks

A request asking more than one value SHALL ask a struct named after it with the `Params` suffix, one public field per value, never a tuple; a reply carrying more than one value besides its error SHALL carry a struct named after its request with the `Data` suffix. A host SHALL read the fields by name.

#### Scenario: A read answered
- GIVEN a host answering `AppYield::Read(params)`
- WHEN it fills the stream's buffer
- THEN it names the stream `params.handle` and the timeout `params.timeout`

#### Scenario: A bind answered
- GIVEN a host binding a datagram socket
- WHEN it replies
- THEN it answers a `NetBindData` naming the socket's `handle` and its `local` address

## MODIFIED Requirements

## REMOVED Requirements
