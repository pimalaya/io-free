---
cairn: tasks
change: the-core-knows-no-request
---

# Tasks

Scope: what Himalaya needs, through its integration (see proposal.md, "Scope"). Each repository: its suite, clippy, `cargo fmt`, its feature combinations, a fresh review of the port, its cairn (spec, log) and CHANGELOG, then one signed commit. Agents stay read-only on git; I commit. Local path patches are never committed.

## 0. Before the go

- [x] Owner rulings of 2026-12-13 (proposal.md, "Rulings")
- [x] The owner's go, with the grants and repositories of "What the owner provides before the go"

## 1. Baselines

- [x] Clone io-fs, io-process and io-notify; io-time is already local
- [x] The harness of the-driver-knows-no-stream: peek, `read_until`, read, write and io-smtp NOOP, with an A/A run
- [ ] Each repository of the wave: test count, clippy state, feature builds, noted in journal.md
- [x] Himalaya's reference binary from `git archive HEAD` of `coroutine-v2`, its command lists and `--json` outputs (local Maildir, loopback testbed) (the binary on 2026-12-13; its outputs at wave 6, beside the new one's)

## 2. Core and net (io-free, io-net, by me)

- [x] io-free: `pump::Refused` and `Request::refuse(why: Refused)` through `vocab!` and `app!`
- [x] io-free: `vocab::Fallible` and `vocab::Lend`; `Answer::fail` and `Answer::lend`; `PeekOrRead` and `read_of` generic over `Lend`, `PeekOrRead::new` documented
- [x] io-free: `Viewed` with its fields, `ViewedOutput` and `Answer::viewed` public; `HostBuffers::drain`; `forward::copy` public
- [x] io-free: the pump forgets a closed stream as it hands out its close; `App::close` gone from `app!` and `app_async!`
- [x] io-free: `vocab!` hands its `$crate` to a group's `@embed`
- [x] io-free: `Handle` and `ReadView` to `buffer`, `Io::peek` to `io`; every domain module, `slot` markers, `route!`, `WRITE_CHUNK` and the domains' `Forward` impls out
- [x] io-free: tests on test requests (read, write, close, wait, clock, a group of another module, the allocation guard); the guard of the line in CI
- [ ] io-free: README and src/lib.rs header on a request defined in the example itself
- [x] io-net: the crate (flake, CI, deny, licenses, AGENTS.md, cairn); `net` with `connect`, `tls`, `datagram`, `wait`; `NetAsk`, `NetAnswer`, `NetSlot`, `NET_WRITE_CHUNK`; its tests from io-free; its spec from requests.md and the delta
- [ ] Miri in both models on io-free and io-net; the harness on them within A/A noise
- [ ] io-free: delta folded, requests.md deleted, log, CHANGELOG

## 3. Domains, io-socks, io-http (2 agents)

- [x] Agent A: io-fs (rewritten on master), io-time (rewritten), io-env, io-process (rewritten), io-random, io-notify (rewritten): each with its `*Ask` trait, its slot, its tests and spec from io-free
- [x] Agent B: io-socks (master), io-http (`coroutine-v2`): on io-net, its layer and `Http` vocabulary on the new paths
- [x] Reviews, commits

## 4. Hosts (2 agents)

- [x] Agent C: io-net-std from io-free-hosts' net, proxy, tls and view modules, the TLS providers as features, `Module` and `Slot` at the root; its tests
- [x] Agent D: io-fs-std, io-time-std (the clock origin), io-env-std, io-process-std, io-random-std from io-free-hosts
- [ ] The specs of io-free-hosts split onto them; reviews, commits

## 5. Libraries (up to 6 agents)

- [x] io-oauth, io-pim
- [x] io-imap (its `App::close` calls)
- [x] io-smtp, io-managesieve (their `App::close` calls); the harness's NOOP case within A/A noise
- [x] io-maildir, io-mbox (its lock host on io-fs-std)
- [x] io-jmap, io-msgraph, io-gmail
- [x] pimalaya-config (its `net` feature on io-net-std, its notify module on io-notify)
- [x] Reviews, commits

## 6. Himalaya (by me)

- [x] Catalogue on io-net-std, io-env-std, io-fs-std (io-mbox's lock host under `mbox`), io-process-std, io-random-std, io-time-std; imports; its test net module
- [x] Suite, every feature set, clippy
- [x] `--json` outputs against the reference binary, every difference explained in journal.md
- [x] Review, cairn log, CHANGELOG, commit

## 7. Push and close

- [ ] Push in dependency order (io-free, domains, io-socks, io-http, hosts, libraries, pimalaya-config, Himalaya), relocking each on the pushed revisions, CI green
- [ ] Log and archive this change; the follow-ups (the other consumers' wave, the notify hosts, async.md) as changes of their own
