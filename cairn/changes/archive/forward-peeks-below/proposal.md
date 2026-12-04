---
cairn: change
id: forward-peeks-below
status: landed
created: 2026-12-04
---

# A forward peeks below

The night audit of 2026-12-03 (nesting and security angles, findings 0, 1, 11, 16, 22 and 27) found the generated `forward` losing track of the bytes it leaves below a layer.

- A forwarded read copied only the layer buffer's current free space and left the rest below. The inner coroutine's next read was forwarded as a new read, which reached the host while bytes waited below: on a socket the peer had already sent its whole reply, so the session hung. io-smtp's own test relay (`ReadBuffer::new(64, 1024)`) hung on any EHLO reply over 64 bytes, the IMAP watch through a 16-byte layer on its IDLE. Peeks inside a layer see the layer's buffer only, so the deadlock `Io::peek` fixed came back through any layer.
- A TLS upgrade was forwarded untouched. A protocol checks for bytes past its STARTTLS reply in the buffer lent to it, the layer's: plaintext padded to end past the layer's copy waited below and was read after the upgrade as if it came over TLS (the CVE-2011-0411 class). io-smtp through a relay accepted forged EHLO capabilities.
- `Forward`'s `key` then `pass` shape asks exactly one request below, so neither fix fits it, and it is published API every io- crate implements for its own requests.
- The generated `forward` took an `Answer` of its own vocabulary only, so a group's sum (`NetYield::forward`) could not serve a vocabulary embedding the group.
- A layer forwarding everything could not be generic over the vocabulary it runs, and a crate's own owned-reply requests hand-wrote their forward.

## What changes

- `Forward` becomes one method, `forward(io, ask, answer)` returning a future, which may ask several requests below and answers the layer's pump once.
- A forwarded read peeks below first. Bytes (or the end of the stream) waiting there are copied without asking the host; otherwise it reads below. It copies as far as the layer's buffer grows, failing with `BufferFull` only when not a byte fits.
- `Io::tls_upgrade` peeks the stream and refuses with `NetError::failed(TlsUpgradeUnread(n))` while any byte is unread, before the host sees it. The forwarded upgrade goes through it, so each level checks its own buffer: the inner coroutine the layer's, the layer the one below.
- The generated `forward` takes `Answer<'_, W, B>` for any `W` yielding its entries.
- `vocab!` implements `forward::Relay<V>` wherever `forward` is callable, and `forward::owned` is the body of a forward whose reply owns its data.

## Consumers

- io-smtp: no source change. Its STARTTLS count stays as defence in depth; through a layer the refusal now comes from the core as `Net(Failed(TlsUpgradeUnread))`. New tests/nesting.rs.
- IMAP port: its three owned-reply requests implement `Forward` with `forward::owned`; a watch through a layer no longer hangs.
- Every io- crate implementing `Forward` writes the new single method. `Io::tls_upgrade` returns a future rather than `Ask`.

Cost: one peek per forwarded read and per upgrade, answered by the layer's own pump with no host round trip.
