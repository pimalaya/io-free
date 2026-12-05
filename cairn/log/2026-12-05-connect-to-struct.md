---
cairn: log
change: connect-to-struct
landed: 2026-12-05
---

# The connect params are a struct

`NetConnect` asks a `NetConnectTo { endpoint, profile }` in place of the `(NetEndpoint, NetProfile)` tuple of connect-profiles, landed the same day: a match names what it takes, as `NetWait` does with `NetWaitFor`. Asked by the owner on 2026-12-05; `Io::connect(endpoint, profile)` is unchanged. `NetTlsUpgrade` stays a tuple.

Capabilities moved: requests ("A connection names its network profile" names the struct).

Verified: `cargo test --all-features` 120 passed, clippy and rustdoc clean.
