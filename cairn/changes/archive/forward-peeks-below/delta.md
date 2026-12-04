---
cairn: delta
change: forward-peeks-below
---

## ADDED Requirements

### Requirement: No unread byte crosses a TLS upgrade

`Io::tls_upgrade` SHALL refuse the upgrade with `NetError::Failed`, its source `TlsUpgradeUnread`, while the stream holds any unread byte, and the host SHALL NOT see it. Through a layer, each level SHALL check its own buffer.

#### Scenario: Plaintext past the reply to STARTTLS
- GIVEN a read bringing the reply to STARTTLS and bytes past it
- WHEN the coroutine consumes the reply and asks the upgrade
- THEN it gets the refusal and the host receives no upgrade

#### Scenario: Plaintext left below a layer
- GIVEN a layer whose buffer holds the reply only, the bytes past it waiting below
- WHEN the inner coroutine, seeing no unread byte, asks the upgrade
- THEN the layer refuses it and the host receives no upgrade

## MODIFIED Requirements

### Requirement: Layers forward what they leave alone

For a vocabulary without groups, `vocab!` SHALL generate a `forward` method on the request sum, asking the request one level down and handing the reply, error included, to the layer's own pump, and SHALL implement `Relay` so that a layer forwarding everything is written once for any vocabulary. `forward` SHALL take the answer of any vocabulary yielding its entries, so a group's sum forwards from a vocabulary embedding it. It SHALL hold entries gated by `#[cfg]`, and stay uncallable, not broken, when a request lacks `Forward`. A `Forward` SHALL be free to ask several requests below before answering once. A forwarded read SHALL take the bytes already unread below, or the end of the stream, before asking the host for more, SHALL copy as many as the layer's buffer grows to hold and leave the rest below, and SHALL answer `NetError::BufferFull` to the inner read when not a byte fits. A forwarded close SHALL forget the layer's buffer for that stream. `forward` SHALL NOT fail.

#### Scenario: A layer over a session
- GIVEN a layer running a coroutine in its own pump over a vocabulary with a gated entry
- WHEN it forwards every request
- THEN the coroutine completes as if driven directly

#### Scenario: A layer's buffer full
- GIVEN a layer whose buffer for a stream reached its limit
- WHEN it forwards the inner coroutine's read
- THEN the inner coroutine gets `NetError::BufferFull`, and the bytes below stay unread

#### Scenario: A reply left below a layer
- GIVEN a peer sending a reply in one read, larger than the layer's buffer is yet, then waiting
- WHEN the inner coroutine reads the reply through the layer
- THEN it gets the whole reply and the host receives one read

## REMOVED Requirements
