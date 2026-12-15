---
cairn: tasks
change: family-two-level-tests
---

- [x] Owner rulings 1 to 8 (proposal), 2026-12-14
- [x] Owner: Q5, option A (ruling 9), 2026-12-14
- [x] Owner: Q6, option A (ruling 10), 2026-12-14
- [x] Owner: io-free F tests go to host crates (ruling 11), 2026-12-14
- [ ] Owner: the async net host (proposal, Open questions)
- [x] Fold rulings 2, 6 and 9 into GUIDELINES tests-002 (.github, uncommitted), 2026-12-14
- [x] tests-002 committed and pushed in .github (51913f5, then Q6 and ruling 11)
- [ ] Inventory the crates not inventoried (proposal, Inventories)
- [ ] Revise each repository's two-level-tests proposal against rulings 2, 5, 6, 8 and 9 and the correction (B and container L rows stay, loopback fakes go, orchestrations become coroutines, hand-driver tests in tests/ counted apart from fake-module tests), then mark it active
- [ ] Work order, dependency first, each repository gated (fmt, clippy all features, tests all and default features with per-binary counts before and after, deny, cairn verify), committed signed by the main session (agents stay read-only on git) and pushed on its work branch, CI green before dependants:
  - [ ] io-free, io-net, io-socks, io-net-std, io-fs-std (host tests: real loopback and rustls peers, tempdirs)
  - [ ] io-http, io-maildir, io-mbox, io-vdir
  - [ ] io-oauth, io-jmap, io-managesieve, io-msgraph, io-pim-discovery
  - [ ] io-imap, io-smtp (its integration suite sends real mail: Stalwart first), io-gmail, io-gcal, io-gpeople, io-gtasks, io-webdav
  - [ ] applications: cardamum, calendula, carillon, Himalaya, neverest, Android (Java seams too), ortie
- [ ] Per repository: library tests a D row names must exist after that library's own rework before the D is deleted
- [ ] Integration gaps (ruling 8): Fastmail credentialed JMAP, Stalwart ManageSieve, Himalaya SMTP send, carillon IMAP and DAV, Android e2e Graph, JMAP send, Google People, pagination
- [ ] Re-measure production and test lines per repository with prodcount.py in this folder (`nix-shell -p python3 tokei --run "python3 -I prodcount.py REPO [REF]"`)
- [ ] Log per repository, then archive this change

Carried over from the same session (not this change):
- [ ] Android e2e on coroutine-v2 (e2e.yml pushed alone to master as fa8e15d3): the watch of 2026-12-14 was stopped by the owner before its result was read; read the run on GitHub or dispatch again with the owner's word
- [x] Himalaya: the network host built only with a network backend, committed and pushed (257f8515, then 4a5fa3ee for the tls and proxy tables in every build, d17a4bdd for the rustdoc link); cardamum, calendula and carillon on the same `io-net-std?/<provider>` form, checked 2026-12-14 with `cargo tree` on `rustls-ring,maildir` (no io-net-std)
- [ ] Relock himalaya, neverest, cardamum and ortie: their uncommitted Cargo.lock pins io-net-std b0f96da (with the withdrawn script feature); relock on 460313c
- [ ] ortie uncommitted: `use io_free::app;` and `crate::` paths in test modules, gate then commit
- [ ] Replace the inline-qualified `io_free::app!` family-wide (about 150 sites, io-free's own doc examples at src/app.rs:200 and :722 first) and write the no-inline-path rule into GUIDELINES crate-004
- [ ] ortie declares rust-version 1.89 while io-net-std needs 1.92 (msrv job of the merge plan)
- [ ] The merge to master (family-migration tasks, step 2) waits for this change

Night run of 2026-12-14 (owner: "go to the end of the plan; at the exit everything committed, pushed and pinned on the latest commits in every app: himalaya, cardamum, calendula, ortie, carillon, neverest, android; review in the morning"):
- [x] Tier 1 (io-free, small io-* crates and std hosts, io-net, io-socks, io-fs-std, io-net-std), tier 2 (io-http, io-maildir, io-mbox, io-vdir, io-oauth), tier 3 (io-jmap, io-managesieve, io-msgraph, io-pim-discovery, io-webdav), tier 4 (io-imap, io-smtp, Google crates) executed by agents in parallel, uncommitted; brief in the session scratchpad execute-brief.md
- [x] Per tier: review the diff stat, commit signed per repository (`test: ...` conventional message, no trailer), push to the work branch (master for io-free, the small crates, io-net, io-socks, io-net-std, io-fs-std, io-pim; coroutine-v2 for the others; ortie's local master pushes to origin coroutine-v2; io-maildir has no upstream set, push to origin coroutine-v2), watch CI
- [x] Applications after the libraries (inventories of calendula, carillon, android, ortie, io-pim, config pending), then ortie's small uncommitted changes and rust-version
- [x] Sweep the "D covers" lists across repositories
- [x] Final relock cascade of the seven apps on the pushed heads (the libraries keep their own locks, some on older family revisions such as io-net and io-socks on io-free 0492a3a) (session scratchpad cascade.sh), pushes spaced so the live suites are not throttled, CI green
- [ ] Owner review: the night report is cairn/log/2026-12-14-family-two-level-tests-night.md; each repository keeps its change active with its owner rows
