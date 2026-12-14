---
cairn: log
change: the-rest-of-the-family-follows
landed: 2026-12-14
---

# The rest of the family follows

The applications in production follow Himalaya onto the split io-free: neverest, cardamum, calendula, ortie, carillon and the Android bridge run on the domain crates and their std hosts, io-free-hosts out of their graphs, with the libraries only they need: io-webdav, io-gcal, io-gpeople, io-vdir, io-gtasks, io-pim-discovery. The notify hosts the split named but left are crates of their own: io-notify-dbus and io-notify-rust (io-notify-zbus stays local, its audit failing on zbus 5's unmaintained crates). Nothing io-free itself holds changed.

Every suite counts the same tests as before on every feature set its CI runs, against a reference built from the sources just before the split, and every application's offline outputs (help, configuration errors, local stores, `--json`, REPL, MCP) match its previous binary; the Android bridge keeps its Rust and JVM test names and outcomes and its Java side untouched.

The owner ruled on the way that a build talking to no network builds no network host: the network crates sit behind the network backend features and the TLS features forward weakly, in cardamum, calendula, carillon and Himalaya (a-local-build-opens-no-socket in its log); ortie and neverest have no build without the network.

The change's journal (archive/the-rest-of-the-family-follows/journal.md) lists every commit, count and open point. Capabilities moved here: none.
