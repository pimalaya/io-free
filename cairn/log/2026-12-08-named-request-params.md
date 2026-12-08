---
cairn: log
change: named-request-params
landed: 2026-12-08
---

# Named request params

The six tuples of the public API became structs with public fields, as the filesystem requests already were: `NetReadParams`, `NetWriteParams`, `NetTlsUpgradeParams`, `NetTlsAcceptParams` and `NetSendToParams` for what the requests ask, `NetBindData` for what a bind replies. The `Io` methods keep their signatures, `Io::bind` giving a `NetBindData`. A host reads `params.handle`, not a position: the README, examples/hello.rs and every test host do.

Tests: 148 passed and 4 ignored before and after. The family moves at its re-pin: the archived change's consumers.txt lists 155 files.

Capabilities moved: requests (a request names what it asks).
