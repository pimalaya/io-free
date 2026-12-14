---
cairn: change
id: family-two-level-tests
status: active
created: 2026-12-14
---

# The family tests on two levels

## Why

The owner ruled on 2026-12-14 (GUIDELINES tests-002, uncommitted in .github) that a crate tests on two levels, with no test code in production. The applications carried scripted networks, fake servers and `#[cfg(test)]` seams in src/ (about 4,000 lines: neverest ~1,780, Android ~1,080 Rust plus 4 Java seams, calendula 366, Himalaya 325, cardamum 263, carillon ~220); the libraries kept scripted hosts in tests/. A shared scripted network was tried in io-net-std (57432dc) and withdrawn the same day (a952e24, 460313c); an io-net-tests crate was rejected.

## Owner rulings, 2026-12-14

1. Two levels. Unit tests in src/ (the closing `#[cfg(test)] mod tests` or sibling tests.rs) touch no network; a coroutine is driven by hand (the peer's bytes in, the bytes it writes out, a reset or a timeout as an answer), which covers failure paths. Integration tests in tests/ run production code only, through the public interface (a library's API, an application's binary, Android's JNI).
2. Integration means production against real implementations: the test accounts (Google pimalaya.org, Microsoft, Fastmail; never Posteo), a real server in a local container (Stalwart, Radicale, maddy, 3proxy), the OS (loopback sockets to a real peer such as a rustls server, a temporary directory, the binary on local files). Only the containers' nature is test. A hand-written peer (scripted network, scripted host, fake IMAP, fake DAV, SMTP sink, stub on a loopback socket) is a fake and goes.
3. No test code in production files: no scripted module, fake, fixture builder, test-only constructor, variant, constant or trait default, no `#[cfg(test)]` item outside the test modules. A failure policy of a host or session (reopen, retry, pool, silence, exchange record) becomes a pure decision a unit test covers.
4. A test fitting neither level is deleted, or replaced by an equivalent unit or integration test.
5. In applications, a helper several test modules need (a hand driver, a store fixture) is copied into each rather than shared through a test-only module: duplicated test code costs less than test code in production.
6. Orchestrations of an application whose command order matters (send then file on one IMAP connection, JMAP import then submit then destroy, the IMAP move fallback, series create and undo, DAV move fallback) become app-owned io-free coroutines, unit tested by hand.
7. The libraries are done now, not later.
8. Integration gaps are filled: the family has the accounts and containers for them (Fastmail credentialed, Stalwart for IMAP, SMTP, JMAP, ManageSieve, CalDAV, CardDAV, Radicale).

## Owner rulings, 2026-12-14 (continued)

9. Q5, tests that install a process-global instrument (option A): io-free tests/allocations.rs, io-net allocations.rs, io-http alloc.rs and log.rs, io-jmap alloc.rs and logs.rs, io-smtp allocations.rs and trace.rs, io-imap append_peak.rs, io-managesieve logs.rs and drip.rs, io-gmail logs.rs and memory.rs, io-msgraph and io-webdav logs.rs (io-pimdir search_plan.rs and search_scale.rs to check). A counting `#[global_allocator]` or a capturing `log::set_logger` is process-wide, so the test cannot share the unit binary; it is a unit test that needs its own process. It lives in tests/, alone in its binary, and drives the coroutine by hand.

## Correction to the inventories

The library inventories counted about 1,700 C rows ("coroutine by hand") because their tests used a "scripted host". Read again on 2026-12-14, io-jmap tests/scripted/mod.rs (`request`, `script`) is already a hand driver: a `Pump` resumed by the test, each yield answered in process with a canned reply, no socket and no peer. Only a module that stands in for a host inside an `app!` catalogue (io-jmap tests/scripted/net.rs `NetServer`) is a fake under ruling 2. The revision of each library inventory separates the two: a hand-driver test is a unit test placed in tests/ and shared there (its only open point is its place, see tasks), a fake-module test is rewritten or deleted.

10. Q6 (option A): a library test that drives a coroutine of the public API by hand from tests/ (category H) stays in tests/, sharing one hand driver per crate. Fakes (a module standing in for a host or the network inside a catalogue, a peer on a socket) go from tests/ as well. Folded into tests-002 the same day.

11. A module written for the tests to stand in for a host or the network in a catalogue is a fake even when the catalogue is the code under test (owner, 2026-12-14: "it is not a test, but code that exists only for the test, so it counts"). io-free's 25 F tests and `a_catalogue_run_allocates_nothing`, and io-net's in-file peers, go: each behaviour is tested in a host crate with its real module (io-net-std, io-env-std, io-time-std and the others), then deleted here.

## Open questions

- No async net host implements `ServeAsync<Net, _>` (io-net-std serves `Serve` only): it blocks the async integration gaps of io-jmap, io-webdav, io-msgraph, io-gmail and others.
- F versus C: a test going through a fake and rewritten by hand is F in some inventories, C, P, U or D in others; the revision keeps F for "goes through a fake today" and names the target in the row.
- Inventories carry `status: proposed`; CAIRN.md allows draft, active, landed or abandoned: normalise to draft.

## Inventories

Each repository holds its inventory, one row per test with its category (D duplicate, U unit rewrite, C coroutine by hand, P policy extraction, L integration, B binary on local files, K keep), its seams with line ranges and its local questions, in cairn/changes/two-level-tests/ (proposal.md, tasks.md, uncommitted): himalaya, neverest, cardamum, calendula, carillon, android, io-imap, io-smtp, io-managesieve, io-http, io-oauth, io-jmap, io-webdav, io-msgraph, io-gmail, io-gcal, io-gpeople, io-gtasks, io-pim-discovery, io-net-std, io-socks, io-net, io-fs-std, io-maildir, io-mbox, io-vdir. Not inventoried yet: io-free, io-time, io-env, io-process, io-random, io-notify and their std hosts, io-notify-dbus, io-notify-rust, io-pim, pimalaya-config, ortie (ortie: 45 pure unit tests in src/, tests/ run the binary against loopback servers of its own OAuth flow, to recheck under ruling 2).

The inventories were written before rulings 2, 5, 6 and 8: B rows (binary on local files) are now integration and stay; L rows on containers and loopback real peers stay; C rows of application orchestrations follow ruling 6; "add a live test" rows become integration work under ruling 8; questions on shared helpers in applications are answered by ruling 5 (libraries: see tasks).

Reference figures (test counts per category, from the inventories): apps neverest D103 U174 C3 P44 L38 B47, Android D34 U180 C2 P86, calendula D20 U70 C9 P3 L20 B118, Himalaya D31 U107 P5 L24 B140, cardamum D18 U78 C3 L19 B94, carillon D9 U39 P23 L10 B49; libraries C about 1,700 (io-imap 439, io-smtp 213, io-http 158, io-jmap 152, io-webdav 140, io-maildir 130, io-managesieve 111, io-vdir 83, io-mbox 71, io-net 54).
