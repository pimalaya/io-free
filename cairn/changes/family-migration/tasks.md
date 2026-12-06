---
cairn: tasks
change: family-migration
---

- [x] Owner's rulings (2026-12-05 evening, section "Owner rulings")
- [x] Wave 0: the filesystem group (io-free 95f3c6f), `FsHost` and `TimeHost` (pimalaya-stream 7774c15); the HTTP layer comes with io-http
- [ ] Wave 1: io-http, io-proxy, io-managesieve. Done by 2026-12-06: io-http (log 2026-12-05-coroutine-v2.md, then review-classes and http-url-log on 2026-12-06), io-managesieve (5969bb8, then review-fixes, connect-and-write-deadlines and url-errors-without-credentials), Himalaya on both (its change one-io-free-host, 21 sieve commands identical on Stalwart). Left: io-proxy.
- [ ] Wave 2: io-jmap, then io-webdav, io-msgraph, io-gmail, io-oauth, then io-gtasks, io-gcal, io-gpeople, io-pim-discovery. Done by 2026-12-06: io-oauth (log 2026-12-05-coroutine-v2.md), io-jmap (2026-12-05, its fresh review's fixes and review-classes on 2026-12-06), io-gmail and io-msgraph (2026-12-06), Himalaya taking all four and io-http through git pins (one-io-free-host, one io-http in the graph). Left: io-webdav, io-gtasks, io-gcal, io-gpeople, io-pim-discovery; the live CI runs (ruling 8) and the re-lock against the pushed branches are in each crate's tasks.
- [ ] Wave 3: io-maildir, io-vdir, io-mbox
- [ ] Wave 4: applications as io-free hosts, one at a time
- [ ] Wave 5: io-pimdir, on the owner's call
- [ ] Owner: question 16 of the proposal, the TLS name a host verifies (io-free's requests spec against pimalaya-stream's `NetHost::tls_upgrade`)
- [ ] Commit and push night 1 (signing key locked from about 23:30 on 2026-12-05, everything after is uncommitted), in this order, re-locking each against the pushed pins (`cargo update --workspace` first where a lock holds path entries, since `cargo update -p` does not match them; then `-p` for stale git entries; check `git diff Cargo.lock` touches only `source` lines): io-free; pimalaya-stream (`-p io-free`); io-pim (`-p io-free`, before io-imap and io-smtp); io-http (`--workspace`, fuzz too; re-stage the whole tree, its index is partly staged; `push -u`, new branch); io-imap (`--workspace`, `-p io-pim`, fuzz `-p io-free`; live CI on push); io-smtp (`-p io-free -p pimalaya-stream -p io-pim`, fuzz; live CI on push); io-managesieve (`--workspace`, fuzz); io-oauth (`push -u`); io-jmap (`push -u`; live CI); io-gmail (fuzz too; `push -u`; live CI); io-msgraph (`push -u`; live CI); Himalaya last (`--workspace`, then `cargo clippy --locked`, its CI uses `--locked`), then its `live` job by `gh workflow run`.
- [ ] pimalaya-stream takes io-proxy through its own `[patch.crates-io]` git pin, which does not reach dependents: every crate or application enabling pimalaya-stream's `net` (or `std`) that re-locks pimalaya-stream past 557d35f must also pin io-proxy on `coroutine-v2` in its `[patch.crates-io]`, or it resolves io-proxy 0.3.0 from crates.io and fails to build. Done in io-pim-discovery; to do in each dependent at its next re-lock (Himalaya first).
