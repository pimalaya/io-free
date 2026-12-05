---
cairn: log
change: connect-profiles
landed: 2026-12-05
---

# A connection names its network profile

`NetConnect` asks `(NetEndpoint, NetProfile)` and `Io::connect` takes both: `NetProfile` is an opaque number the application gives a set of network settings, `NetProfile(0)` by default, so a host serving several backends, each configured with its own TLS and proxy, opens each stream with the settings of its own and upgrades it with the same. Ruled by the owner on 2026-12-05 (io-pim cairn/changes/backends-with-their-own-network). Breaking for every consumer: pimalaya-stream's `NetHost`, io-smtp, io-imap, io-pim's tests and Himalaya follow.

Capabilities moved: requests (added "A connection names its network profile").

Verified: `cargo test --all-features` 120 passed, clippy on all targets and features clean, rustdoc with warnings denied clean. The proxy layer of tests/tls.rs now connects to its proxy with the profile it was asked. No change to src/driver.rs, so no Miri run.
