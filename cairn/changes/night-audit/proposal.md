---
cairn: change
id: night-audit
status: active
created: 2026-12-03
---

# Night audit of the core and io-smtp

pimalaya-coroutine is about to be pushed and io-smtp pinned to it, and every io- crate will be written on it. Before that, one night attacks both from every angle at once: soundness under Miri, security, generated situations (the fuzz equivalent, as pimdir's sync oracle did), nesting, speed, allocations, optimisation, and full coverage. The night ends on gates and a report, not on a list of findings.

## Scope

- pimalaya-coroutine at f91e424, whole crate.
- io-smtp on `flat-io`, committed as a baseline before the night (it holds about 48 uncommitted files today), client and server.
- The IMAP scratch port (~/code/pimalaya/.flat-io/io-imap-flat) only as a consumer: its suite must stay green after any core fix.
- Out of scope: other io- crates, publishing, pushing, pinning.

## Angles

Each angle is one agent working in its own worktree, read-only on git. Its report holds findings, each with a test failing against the current tree, sorted by door: soundness or data (UB, a wrong reply, a lost or duplicated byte, a leak), one-way (an API change that would break consumers once published), patchable (anything else). Each finding names the guard that closes its class, not only the instance. The night ends at 07:00 on 2026-12-04, report included.

1. Core soundness. Every `unsafe` of src/driver.rs (relife of replies and views, the waker data pointer, `Send` claims, peek and lend), every misuse reachable from safe code panicking instead of UB, new adversarial tests in tests/soundness.rs. Runs them under Miri.
2. io-smtp security. Panics reachable from network bytes (a panic is a host crash), unbounded growth (reply lines, multi-line replies, server commands, buffers), CRLF and command injection in commands built from caller input, DATA dot-stuffing, secrets in logs and `Debug`. One case singled out: plaintext bytes buffered before a STARTTLS upgrade must never be read after it (the CVE-2011-0411 class), now that the core keeps unread bytes across coroutines and peeks at them; the same for the server side.
3. Core generated situations. A model-based harness: random coroutine programs (reads until, peeks, writes, sleeps, nested coroutines and layers) against random host schedules (every chunking of the byte stream, failures, timeouts and interruptions at any request, buffer limits), checked against a plain reference model. Invariants: the result does not depend on chunking, no byte lost or read twice across coroutines on one stream, buffers stay within their limit, a failure reaches the coroutine that asked, nothing is asked after completion. Lands as a seeded bounded test in tests/ plus a cargo-fuzz target in a new fuzz/ folder.
4. io-smtp differential. The engine of io-smtp master (before flat-io) against flat-io, lockstep, over generated server conversations and every chunking: same bytes written, same outcome. Plus an exhaustive fault table: each request of each scripted session failed in turn with each `NetError` kind, expecting the error back, no panic, no request after it. Checks that the existing fuzz targets (reply, server) still cover flat-io.
5. Nesting. Layers several deep, pumps in pumps, `forward` through groups, peek, failure, interruption and close through layers, bytes left in a layer's buffer when its inner coroutine completes, SMTP spoken over a layer (a cipher or proxy written as a coroutine). Finds what composition loses or reorders.
6. Speed. Cost per request of the driver and the pump, a whole SMTP session and a large DATA, master against flat-io. Measured on an idle core checked against other sessions, binaries on ext4 in three copies, an A/A check within 1% first. Candidate optimisations come with their measured gain.
7. Allocations and size. A counting allocator: allocations per request, per command, per MB of DATA, master against flat-io (the core claims none in the driver; requests own their bytes, so write chunks copy). Future sizes of nested coroutines, monomorphisation (`cargo llvm-lines`), binary size of an example.
8. Coverage. Full line coverage of both crates with tarpaulin (llvm engine), cross-checked with `cargo llvm-cov` on the `Pump::resume` lines tarpaulin reports uncovered. Missing behaviour gets a real test, dead code is deleted, a line left uncovered is named with its reason. No code restructured to move the number.

9. The io- family. Every other io- crate read against the core: what it needs that the core offers, lacks or must change (streaming bodies, push and long polling, several connections, filesystem I/O, process runs, layers such as HTTP over the network or a proxy), and a migration confidence per crate with its blockers. Read-only, reported, not judged.
10. The apps. himalaya, neverest and the Android app, which between them cover a CLI, a sync engine and a phone: how each hosts coroutines today (std, threads, async runtimes, JNI), what the flat model changes for it (cancellation, concurrency across accounts, IDLE, buffers), and a confidence per app. Read-only, reported, not judged.

Miri is a job, not an agent: the core's whole suite under stacked and tree borrows, started first and run again on the final tree. io-smtp has no `unsafe`, but its 200 library tests drive the core through deep real coroutine shapes, so its library suite runs under tree borrows without TLS (`--no-default-features --features client,server,scram`); rustls and tokio stay out (FFI).

## The night

0. Before (main session, owner awake): rulings below; commit io-smtp `flat-io`; a nightly toolchain with miri and rust-src through nix (rustup has none), cargo-fuzz, tarpaulin, llvm-lines and llvm-cov checked; baselines recorded (test counts, coverage, sizes); free cores checked against other sessions; df of /tmp.
1. Attack: Miri jobs in the background, agents 1 to 8 in parallel.
2. Judge, finding by finding, proactively. A verifier replays the finding from the code alone and keeps it only if a test fails against the tree. Two judges then read it apart: one argues for applying it, one against (cost, scope creep, a measured gain too small, a rule the owner already ruled). The finding is applied when it reproduces and both judges agree; a split or an unreproduced finding goes to the report with both arguments, not applied.
3. Apply (main session, one change at a time, in the order soundness and data, then one-way, then patchable): each applied finding lands with its failing-first test, its cairn change and log, the suites of both crates and the IMAP port green, and its own commit. Nothing is published yet, so a one-way change costs little tonight and is judged like the others; owner rulings of 2026-12-03 (an `Arc` behind `NetError::Failed`, `Answer` as the only way to answer, the peek, an interruption as a stop) are not reopened, a finding against one going to the report.
4. Gates on the final tree: Miri green in both models, coverage full or every uncovered line justified, each fuzz target run for a set time with no crash, clippy, docs, fmt, io-smtp and the IMAP port green, cairn conformant.
5. report.md in this folder: what landed and why, what was judged out and why (both arguments), measurement tables, what was not covered.

Stop rule: the night lands fixes and reports; it never pushes, tags, publishes, nor pins io-smtp. "The next audit finds nothing" is not the target; "nothing found later forces a breaking change of the core" is.

## Rulings

- Commits: ruled 2026-12-03, unsigned and unpushed, io-smtp `flat-io` committed before the night (14db6fa once re-signed), each applied finding its own commit; the night's commits were re-signed on 2026-12-04 and later commits are signed.
- New infrastructure (ruled yes): a fuzz/ folder and a fuzz devShell in pimalaya-coroutine, like io-smtp's; no new dev-dependency in either crate (the generator is a seeded in-house PRNG).
- Agent budget (ruled yes): eight attack agents, then three per finding (a verifier, two judges), run as one workflow; with 20 to 40 findings that is 70 to 130 agents over the night, well above the usual ten-agent guideline.
