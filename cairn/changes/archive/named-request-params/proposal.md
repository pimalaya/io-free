---
cairn: change
id: named-request-params
status: landed
created: 2026-12-08
---

# Named request params

## Why

The owner noticed on 2026-12-08 that the network requests still asked tuples, while the filesystem ones already named their fields (`FsFileWriteParams`, `FsPathPair`). A host matched `AppYield::Read((handle, _))` and `AppYield::Write((_, bytes))`, reading positions instead of names; `params.handle` reads better than a destructured tuple.

## What

Each of the six public tuples becomes a struct with public fields:

- `NetRead` asks `NetReadParams { handle, timeout }`;
- `NetWrite` asks `NetWriteParams { handle, bytes }`;
- `NetTlsUpgrade` asks `NetTlsUpgradeParams { handle, host, alpn }`;
- `NetTlsAccept` asks `NetTlsAcceptParams { handle, alpn }`;
- `NetSendTo` asks `NetSendToParams { handle, peer, datagram }`;
- `NetBind` replies `NetBindData { handle, local }` (naming-009: a data companion keeps its verb).

The `Io` methods keep their signatures, except `Io::bind`, whose future gives a `NetBindData`. Private tuples (`NetFilter` fields, `ReadBuffers`, the pump and driver states) stay.

The README, examples/hello.rs and every test host read `params.handle` instead of destructuring.

## Consumers

Breaking for every host and layer matching on these requests: consumers.txt lists the 155 files in the family (io-imap, io-smtp and io-managesieve hold most of them, in their scripted hosts). They move at the re-pin pass of the family migration.
