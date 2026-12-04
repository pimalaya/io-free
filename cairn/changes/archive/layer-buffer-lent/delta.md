---
cairn: delta
change: layer-buffer-lent
---

## ADDED Requirements

### Requirement: A layer's buffer lives as long as its stream

A forwarded read SHALL move the bytes it takes below, already unread there or read, into the layer's buffer, consuming them below. A layer's buffer for a stream SHALL therefore live as long as the stream, lent to each of its pumps like the host's, so the bytes a coroutine left unread reach the next coroutine run by a layer on that stream.

#### Scenario: Two layers in turn over one stream
- GIVEN a read below bringing two replies at once
- WHEN a layer over a lent buffer runs a coroutine consuming the first reply, then another layer over the same buffer runs the next coroutine
- THEN the next coroutine completes on the second reply and the host receives one read

## MODIFIED Requirements

## REMOVED Requirements
