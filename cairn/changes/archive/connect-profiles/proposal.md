---
cairn: change
id: connect-profiles
status: landed
created: 2026-12-05
---

# A connection names its network profile

## Why

An application host serves several backends, each configured with its own TLS settings (trusted certificates, client certificate, provider) and its own proxy, while `NetConnect` asks only an endpoint: the host cannot tell whose connection it opens, so every backend connects with the same settings (io-pim cairn/changes/backends-with-their-own-network, ruled by the owner on 2026-12-05).

## What

- `NetProfile`, an opaque number the application assigns to a set of network settings, `NetProfile(0)` by default.
- `NetConnect` asks `(NetEndpoint, NetProfile)`; `Io::connect` takes both. io-free names no TLS or proxy type: the host maps a profile to its settings and keeps the profile of each stream it opened for a later TLS upgrade.

Breaking for every consumer: pimalaya-stream's `NetHost`, io-smtp, io-imap, io-pim's tests and Himalaya follow.
