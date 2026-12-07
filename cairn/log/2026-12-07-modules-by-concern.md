---
cairn: log
change: modules-by-concern
landed: 2026-12-07
---

# Modules by concern

The owner's review of 2026-12-07 (point 2) found modules holding too varied content: src/io.rs carried the `Io` methods of five groups while src/fs.rs carried its own, src/datagram.rs mixed the multi-handle wait with datagram sockets, and src/fs.rs held fifteen requests in 699 lines. The module path now names the domain then the target, per the naming rule `<Domain><Target><Verb>`.

src/io.rs keeps `Io`, `r#yield`, `AsIs` and `WRITE_CHUNK`; each group's `Io` methods moved beside its requests. src/net.rs keeps the stream requests (read, write, close), `Handle`, `NetError`, `NetFallible`, `NetOutOfStep`, `ReadView`, `NetIo` and the `Net` group, with net/connect.rs, net/tls.rs, net/wait.rs and net/datagram.rs; src/datagram.rs is gone. src/fs.rs keeps `FsError`, `FsFallible`, `FsIo` and the `Fs` group, with fs/file.rs, fs/dir.rs and fs/path.rs. `NetFallible` and `FsFallible` are implemented once per group, in net.rs and fs.rs (the datagram module had its own copy of the macro). `net_group!`, `fs_group!` and `datagram_group!` emit the new paths; `vocab!` and `capability!` emitted none that moved. No request, reply, method or generated code changed beyond the paths.

The docs were cut to the guidelines' ceilings: module headers of one or two sentences, paragraphs of four lines at most, item docs of one line and three more; the lib.rs header keeps every section, denser. The rule that a vocabulary with every entry gated out is empty, which only the `vocab!` docs carried, moved to the spec. The layout guard (check-rust-layout.sh) passes: tests carry a `//! # Title` header, consts come first, each type is followed by its impls (driver.rs, pump.rs, io.rs, net.rs and three tests moved items).

The README was rewritten around what the crate does, with examples/hello.rs shown as is: a coroutine saying hello and reading the reply line, and a pump loop answering from canned bytes. tests/readme.rs fails when the README's block and the file differ (seen failing once, when rustfmt rewrapped the example).

148 tests pass (the README test added), 4 ignored; clippy clean on all targets, `--no-default-features` builds, docs build with warnings denied. Miri passes the whole suite in both aliasing models.

Consumers: every io-* crate on io-free, pimalaya-stream, pimalaya-tests and the apps import moved paths: 116 files in 24 crates, listed per file in cairn/changes/archive/modules-by-concern/consumers.txt. The datagram and wait items have no user in the family; `NetTlsAccept` none yet. Glob imports of `io_free::net::*` lose the connect and TLS items. The prototype.diff of cairn/changes/the-driver-knows-no-stream was made against the tree before this change: its src/io.rs hunks now belong to src/net.rs.

Capabilities moved: requests (requests live in the module of their group, added), vocabulary (groups and capabilities, modified).
