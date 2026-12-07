---
cairn: change
id: modules-by-concern
status: landed
created: 2026-12-07
---

# Modules by concern

## Why

The owner's review of 2026-12-07 (point 2, approved) found modules holding too varied content. src/io.rs held the `Io` methods of the network, process, time, random and datagram requests, while src/fs.rs held its own. src/datagram.rs mixed the multi-handle wait, which streams use too, with datagram sockets, every item named `Net*`. src/net.rs held streams, connections and TLS; src/fs.rs (699 lines) held one error, nine params types, fifteen requests and their methods.

The module tree now follows the naming rule `<Domain><Target><Verb>`: the module path is the domain, then the target (`io_free::net::wait::NetWait`, `io_free::fs::file::FsFileRead`).

## What

- Each request group's `Io` methods live in that group's module, as fs.rs did: src/io.rs keeps `Io`, `r#yield`, `AsIs` and `WRITE_CHUNK`.
- src/net.rs keeps `Handle`, `NetError`, `NetFallible`, `NetOutOfStep`, `ReadView`, `NetRead`, `NetWrite`, `NetClose`, `NetIo`, the `Net` group and `net_group!`, with the read, peek, write and close methods. Its submodules: net/connect.rs (`NetEndpoint`, `NetProfile`, `NetConnectTo`, `NetConnect`, `Io::connect`), net/tls.rs (`NetTlsUpgrade`, `NetTlsAccept`, `TlsUpgradeUnread`, `Io::tls_upgrade`, `Io::tls_accept`), net/wait.rs (`NET_WAIT_HANDLES`, `NetHandles`, `NetWaitFor`, `NetWoken`, `NetWake`, `NetWait`, `Io::wait`, the `Answer` methods answering a wait) and net/datagram.rs (`NET_FILTER_BYTES`, `NetFilter`, `NetBind`, `NetSendTo`, `DatagramIo`, the `Datagram` group, `datagram_group!`, `Io::bind`, `Io::send_to`).
- src/datagram.rs goes, split between net/wait.rs and net/datagram.rs.
- src/fs.rs keeps `FsError`, `FsFallible`, `FsIo`, the `Fs` group and `fs_group!`. Its submodules: fs/file.rs (the `FsFile*` requests, their params, `FsFileWriteMode`, the `file_*` methods), fs/dir.rs (the `FsDir*` requests, `FsDirEntry`, `FsDirRemoveParams`, the `dir_*` methods), fs/path.rs (the `FsPath*` requests, `FsPathPair`, `FsMeta`, `FsKind`, the `path_*` methods).
- The `Io` methods of `ProcessExec`, `TimeNow`, `TimeSleep` and `RandomBytes` move to src/process.rs, src/time.rs and src/random.rs.
- A module with code is foo.rs beside foo/, never foo/mod.rs; nothing is re-exported. `NetFallible` and `FsFallible` are implemented once per group, in net.rs and fs.rs.
- `net_group!`, `fs_group!` and `datagram_group!` emit the new paths; `vocab!` and `capability!` emit none that moved.
- The docs are cut to the guidelines' ceilings (inline-001, inline-002, header-004), and the layout guard (check-rust-layout.sh) passes: test headers, consts first, each type followed by its impls.

No behaviour changes: no request, reply, method signature or generated code changes beyond the paths.

## Consumers

Every public path that moved breaks its users: every io-* crate on io-free, pimalaya-stream, pimalaya-tests and the apps (the change's log lists each path and its users). Before 1.0.0, so acceptable; the family re-pins in one round with the-driver-knows-no-stream, which breaks the driver.
