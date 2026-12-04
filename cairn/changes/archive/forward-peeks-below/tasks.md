---
cairn: tasks
change: forward-peeks-below
---

# Tasks

- [x] Regression tests, failing first: tests/nesting.rs (a read left below, a second reply left below, three layers over every chunking, an upgrade over unread bytes direct and through a layer)
- [x] tests/groups.rs, failing to build first: a group's `forward` from a vocabulary embedding it
- [x] `Forward` as one async method; `Forwards` follows
- [x] Forwarded read peeks below, copies as far as the layer's buffer grows (`Answer::read`, crate-private)
- [x] An empty spare slice from a custom `HostBuffers` counts as a full buffer in the copy loop, so it cannot spin recording a false end of the stream
- [x] `Io::tls_upgrade` refuses over unread bytes with `TlsUpgradeUnread`; the forwarded upgrade goes through it
- [x] Generated `forward` generic over the answering vocabulary; `Relay` generated; `forward::owned`
- [x] io-smtp tests/nesting.rs: relays and XOR layers to depth three, STARTTLS injection through a relay, a seeded sweep, `Send`
- [x] IMAP port: `Forward` with `forward::owned`, a watch through a layer
- [x] Miri on tests/soundness.rs, stacked and tree borrows
- [x] Fold into spec, log, archive; CHANGELOG
