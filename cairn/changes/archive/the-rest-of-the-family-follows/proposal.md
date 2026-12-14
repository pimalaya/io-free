---
cairn: change
id: the-rest-of-the-family-follows
status: landed
created: 2026-12-14
---

# The rest of the family follows

## Why

the-core-knows-no-request moved io-free, its seven domains, their std hosts and the 28 repositories Himalaya needs onto the split family (pushed 2026-12-14). The other applications in production (neverest, cardamum, calendula, ortie, carillon) still run on io-free-hosts, and so do the libraries only they need. The owner asked on 2026-12-14 for their migration, without commits.

## What

- Libraries: io-webdav, io-gcal, io-gpeople (net, like io-jmap's 5bd0a7f), io-vdir (fs and random, like io-maildir's 0f03923).
- Notify hosts, named after their backends as the split proposal ruled: io-notify-dbus, io-notify-zbus, io-notify-rust, built from io-free-hosts' notify modules on io-notify, shaped like the six std hosts. Local directories, no repository yet.
- Applications: neverest, cardamum, calendula, ortie, carillon, each like Himalaya's fc2468d6 (`coroutine-v2`): the std host of each domain in place of io-free-hosts, the TLS and vendored features forwarded to io-net-std, types from the domain crates, nothing a user sees changing.
- Path patches in an untracked .cargo/config.toml while nothing is pushed; each Cargo.lock records them until the relock on pushed revisions.

## Not in it

io-google, pimalaya-tests, linux; tags and releases; io-notify-zbus (its cargo-deny failure on zbus 5 waits on the owner); the follow-ups of the-core-knows-no-request. io-gtasks, io-pim-discovery and android joined on 2026-12-14, the bridge needing the first two.

## Done when

Every suite (default, all features, and the CI matrix of each repository) counts the same tests as before and passes, clippy and rustdoc clean under `-D warnings`, cargo-deny clean, no io-free-hosts left in the graph of the five applications, specs, changelogs and logs updated.
