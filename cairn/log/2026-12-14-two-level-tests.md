---
cairn: log
change: two-level-tests
landed: 2026-12-14
---

# Tests on two levels

GUIDELINES tests-002 and the owner's rulings of 2026-12-14 (cairn/changes/family-two-level-tests): ruling 10 keeps the hand-driven tests of the public API in tests/, ruling 11 reads a module written by the tests to stand in for a host inside a catalogue as a fake even when the catalogue is the code under test, so its behaviour is tested in a host crate with its real module, then deleted here. The change stays active on question Q4 (tests/readme.rs) and on eleven tests a host crate carries only in part.

Unit tests moved to src/: the four `ReadBuffer` tests of tests/api.rs to src/buffer.rs (consumed_bytes_are_compacted_before_growing merged with consumed_bytes_make_room_without_growing, now checking the bytes kept as well as the room), `take` over plain, grouped and gated entries to src/vocab.rs with its own group of test requests, and a catalogue gated out whole to src/app.rs.

Moved to host crates and deleted here (ruling 11): seven catalogue tests to io-net-std (a library coroutine on the catalogue, an `App` outliving its configuration, out-of-step marks cleared by a close, buffers sized by the application, the misuse `with_buffers` guards against, marks kept on borrowed buffers, unread bytes crossing `App`s), two to io-env-std (a failed request and the run going on, a catalogue borrowing nothing), the async `#[cfg]` line and the five `run_traits!` tests to io-random-std, with tests/run_traits.rs gone. The run part of `a_catalogue_run_allocates_nothing` is now also tested in io-time-std's own allocation binary. The table of moves is in the change's tasks.md.

Kept, for the owner: the tests whose behaviour no real module shows whole (a borrowed view, two real modules for one slot, a wait in the net module, a notification forwarded by a layer, the slot probe of a gated line, the front's environment read, a nested front allocating nothing) and the three async stream tests, blocked by the family's open question on an async net host.

Also: the inline `io_free::app!`, `app_async!`, `run_traits!` and `vocab!` of tests/ and of the doc examples of src/app.rs and src/run.rs are imported instead.

Tests: 149 before, 133 after, with all features and by default (9 ignored doc tests both times): lib 9 to 14, api 29 to 25, app 17 to 7, app_async 4 to 3, macros 11 to 10, run_traits 5 to none, the other binaries unchanged. Miri not rerun: no change touches the driver, the pump or the soundness suites.

Consumers moved: none.
