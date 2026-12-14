---
cairn: tasks
change: two-level-tests
---

# Tasks

- [ ] Owner rulings on Q1 to Q4 of the proposal. Q1 is answered by ruling 11 (B: move to the host crates, then delete here) and Q2 by ruling 10 (the H tests stay in tests/), which makes Q3 moot; Q4 (tests/readme.rs) stays open.
- [x] Move the four `ReadBuffer` tests of tests/api.rs to the test module of src/buffer.rs, consumed_bytes_are_compacted_before_growing merged with consumed_bytes_make_room_without_growing (the merged test keeps the first name and checks the room and the bytes kept).
- [x] Move take_picks_plain_grouped_and_gated_entries to the test module of src/vocab.rs, with a group of test requests there.
- [x] Move a_catalogue_gated_out_whole_runs_what_asks_nothing to a test module closing src/app.rs.
- [ ] Move readme_shows_the_hello_example as ruled in Q4 (open: left as it is).
- [x] The 25 F tests and a_catalogue_run_allocates_nothing under ruling 11: each behaviour first tested in a host crate with its real module, green there, then deleted here (table below). Tests a host cannot carry whole stay, for the owner.
- [x] The 100 H tests and tests/common/mod.rs stay in tests/ (ruling 10); CONTRIBUTING.md and the header of tests/soundness.rs unchanged (Q3 moot).
- [x] Keep tests/allocations.rs alone in its binary (ruling 9).
- [x] Replace the inline `io_free::app!`, `io_free::app_async!`, `io_free::run_traits!` and `io_free::vocab!` of tests/ and of the doc examples of src/app.rs and src/run.rs by imports.
- [x] Gate: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` default and all features, `cargo test` default and all features, `cargo deny check`, cairn/verify.sh. Miri not rerun: no change touches src/driver.rs, the pump or the soundness suites. Counts per binary before (lib 9, allocations 8, api 29, app 17, app_async 4, groups 1, layers 4, macros 11, nesting 9, readme 1, run 14, run_traits 5, soundness 37: 149) and after (lib 14, allocations 8, api 25, app 7, app_async 3, groups 1, layers 4, macros 10, nesting 9, readme 1, run 14, soundness 37: 133), the same with all features and by default.
- [x] Log 2026-12-14-two-level-tests.md.
- [ ] Archive the change once the owner rules on Q4 and on the tests kept below.

## Moves (ruling 11)

| io-free test (from) | To |
| --- | --- |
| api.rs consumed_bytes_are_compacted_before_growing | src/buffer.rs, same name, merged with consumed_bytes_make_room_without_growing |
| api.rs consuming_past_the_end_saturates | src/buffer.rs, same name |
| api.rs consuming_advances_the_view | src/buffer.rs, same name |
| api.rs a_removed_stream_starts_over | src/buffer.rs, same name |
| macros.rs take_picks_plain_grouped_and_gated_entries | src/vocab.rs, same name |
| app.rs a_catalogue_gated_out_whole_runs_what_asks_nothing | src/app.rs, same name |
| app.rs a_library_coroutine_runs_on_the_catalogue | io-net-std tests/answer.rs every_request_of_the_group_is_answered |
| app.rs an_app_owning_its_views_outlives_its_configuration | io-net-std tests/answer.rs an_app_outlives_the_configuration_it_was_built_from |
| app.rs closing_a_stream_clears_its_out_of_step_mark | io-net-std tests/catalogue.rs, same name |
| app.rs an_application_sizes_the_read_buffers | io-net-std tests/catalogue.rs, same name |
| app.rs buffers_moved_into_the_app_lose_their_mark_on_a_panic | io-net-std tests/catalogue.rs, same name (the real host blocks on a zero-capacity read: the test bounds it with a read deadline and checks the stream is not refused out of step) |
| app.rs a_run_over_borrowed_buffers_keeps_its_mark_on_a_panic | io-net-std tests/catalogue.rs, same name |
| app.rs unread_bytes_cross_apps_through_borrowed_buffers | io-net-std tests/catalogue.rs, same name |
| app.rs a_failed_request_and_the_coroutine_goes_on | io-env-std tests/env.rs, same name (Unix) |
| app.rs a_catalogue_borrowing_nothing_builds_from_any_configuration | io-env-std tests/env.rs, same name |
| app_async.rs an_async_catalogue_line_follows_its_cfg | io-random-std tests/random.rs asynchronous::gated::an_async_catalogue_line_follows_its_cfg |
| run_traits.rs a_library_command_runs_on_a_blocking_catalogue | io-random-std tests/random.rs, same name |
| run_traits.rs a_library_command_runs_on_an_async_catalogue | io-random-std tests/random.rs asynchronous::, same name |
| run_traits.rs a_command_runs_as_the_runner_would_run_it | io-random-std tests/random.rs, same name |
| run_traits.rs a_library_command_runs_over_borrowed_buffers | io-random-std tests/random.rs, same name |
| run_traits.rs a_library_command_runs_async_over_borrowed_buffers | io-random-std tests/random.rs asynchronous::, same name |

tests/run_traits.rs is gone.

## Kept for the owner

A host crate carries part of these behaviours, not all: deleting them would leave the rest untested.

| io-free test | Carried in a host crate | Not carried |
| --- | --- | --- |
| app.rs a_connect_goes_through_the_module_front | io-net-std tests/proxy.rs tunnels_without_authentication (3proxy, CI job proxy): the front nested on the catalogue | the front's `EnvGet` reaching a real env module (io-net-std's system-proxy tests use a fake until its Q4) |
| app.rs an_overridden_module_answers_in_its_slot | io-time-std tests/time.rs a_replaced_module_answers_in_its_slot: a module replaced on the `App` | two catalogues differing by a module type in one slot (no host crate holds two real modules for one slot) |
| app.rs a_module_borrows_its_sink | none | no host module borrows its view |
| app.rs a_shared_view_and_a_borrowed_one_build_one_app | none | the same |
| app.rs one_module_owns_every_stream_of_its_slot | io-net-std tests/datagram.rs the_net_module_numbers_and_closes_sockets_and_streams_together | the wait on several streams (io-net-std refuses `NetWait`) |
| app.rs a_catalogue_line_follows_its_cfg | io-env-std tests/env.rs, same name: the exhaustive patterns | the slot probe against a catalogue holding the gated-out slot |
| app.rs a_layer_forwards_its_requests_into_the_catalogue | io-net-std tests/catalogue.rs, same name: the open and the env read | the notification |
| app_async.rs an_async_catalogue_runs_a_fronted_connect | none | no async net host (family open question) |
| app_async.rs a_dropped_run_marks_its_stream_until_closed | none | the same |
| app_async.rs a_dropped_run_over_borrowed_buffers_marks_them | none | the same |
| allocations.rs a_catalogue_run_allocates_nothing | io-time-std tests/allocations.rs a_catalogue_run_allocates_nothing: a run of now and sleep | a nested front run (no real front allocates nothing) |
