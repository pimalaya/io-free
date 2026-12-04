---
cairn: log
change: forward-peeks-below
landed: 2026-12-04
---

# A forward peeks below

The night audit of 2026-12-03 found the generated `forward` leaving bytes below a layer out of everyone's sight. A forwarded read copied only the layer buffer's current free space, and the next forwarded read asked the host while the rest waited below: a session through a layer hung on any reply larger than the layer's buffer was yet (io-smtp's test relay on a long EHLO reply, the IMAP watch on its IDLE). A forwarded TLS upgrade went down untouched, so plaintext padded past the layer's copy of a STARTTLS reply was read after the upgrade as if it came over TLS: io-smtp through a relay accepted forged EHLO capabilities.

`Forward` is now one method returning a future, free to ask several requests below. A forwarded read peeks below first and copies what waits there without a read, as far as the layer's buffer grows. `Io::tls_upgrade` refuses with `TlsUpgradeUnread` while the stream holds any unread byte, before the host sees it, and the forwarded upgrade goes through it, so every level checks its own buffer. The generated `forward` takes the answer of any vocabulary yielding its entries, so `NetYield::forward` serves a vocabulary embedding the network group; `vocab!` implements `Relay` for a layer generic over the vocabulary; `forward::owned` is the forward of a request whose reply owns its data.

io-smtp changed no source and gained tests/nesting.rs; the IMAP port implements `Forward` for its three requests with `forward::owned` and gained a watch through a layer.

Capabilities moved: buffers (no unread byte crosses a TLS upgrade), vocabulary (layers forward what they leave alone).
