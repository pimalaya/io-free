---
cairn: change
id: two-level-tests
status: active
created: 2026-12-14
---

# Tests on two levels (GUIDELINES tests-002)

## Why

GUIDELINES tests-002 and the owner's rulings of 2026-12-14 (cairn/changes/family-two-level-tests, which this change does not edit) leave a crate two levels of tests: unit tests in src/, no network, a coroutine driven by hand; integration tests in tests/, production code through the public interface against real implementations. A test installing a process-global instrument lives in tests/, alone in its binary, driven by hand (ruling 9). This proposal is io-free's own inventory; it changes no code.

io-free is the core: the driver, the pump, the buffers, the layers and the catalogue macros. It performs no I/O and knows no request: its tests bring their own request domain (tests/common/mod.rs, 825 lines, a stream group, a clock, an environment and a notification) the way a request crate would.

Read against the correction of the family plan, the suite splits in three:

- 100 tests resume a `Pump` themselves and answer each yield in process with a canned reply (`host`, `echo`, `wake_with`, `Host` in tests/run.rs, and the `peer` helpers of tests/layers.rs and tests/nesting.rs, which are hand drivers despite their name: a `Pump` loop, no socket). They are H; their place is the family's open question Q6.
- 25 tests run through an `app!` or `app_async!` catalogue whose modules are written by the test (a canned stream peer, an environment from pairs, a notification sink, an echo). Under ruling 2 a module standing in for a host inside a catalogue is a fake, so they are F. Yet in io-free the catalogue is the code under test and the module its input: no real module can exist here, every real host (io-time-std, io-env-std, io-net-std, ...) depending on io-free itself, so a dev-dependency would build a second io-free whose types do not match. Question Q1 asks how to read them.
- 7 tests check a pure function (a `ReadBuffer` operation, `take`, a macro expansion, the README): U, moved to src/.

## Summary

Pure unit tests in src/: 9 (src/buffer.rs).

Classified: 140 tests, all in tests/.

| Category | Count | Where |
| --- | --- | --- |
| D, duplicate | 0 | |
| U, unit | 7 | api.rs 4, macros.rs 1, app.rs 1, readme.rs 1 |
| H, hand driver in tests/ | 100 | soundness.rs 37, api.rs 25, run.rs 14, macros.rs 10, nesting.rs 9, layers.rs 4, groups.rs 1 |
| F, fake module | 25 | app.rs 16, run_traits.rs 5, app_async.rs 4 |
| C, O, P | 0 | |
| G, global instrument | 8 | allocations.rs 8 (7 by hand, 1 through test modules) |
| I, integration | 0 | |
| K, keep otherwise | 0 | |

Per test binary today (test attributes counted, no build, doctests apart): lib 9, allocations 8, api 29, app 17, app_async 4, groups 1, layers 4, macros 11, nesting 9, readme 1, run 14, run_traits 5, soundness 37.

After, with Q6 answered "stay" and Q1 answered A (keep): lib 16, allocations 8, api 25, app 16, app_async 4, groups 1, layers 4, macros 10, nesting 9, run 14, run_traits 5, soundness 37, the readme binary gone. With Q6 answered "move": lib 141 (the 100 H and, under Q1 A, the 25 F join src/), allocations 8 alone in tests/. Miri runs `cargo miri test` over every binary in CI, so either place keeps the soundness suite under Miri.

## Tables

### tests/api.rs

Driver: `host` (lines 45-113, 69 lines), a `Pump` over `App` answering every request, one byte per read; `wake_with` (lines 753-787, 35 lines) answers waits. Other tests resume inline.

| Test | Cat. | Reason | Target |
| --- | --- | --- | --- |
| every_request_reaches_the_host | H | Every test request through `Io`, answered by `host`. | Q6 |
| ask_takes_any_request_and_keeps_what_the_closure_returns | H | `Io::r#yield` with a mapping closure, through `host`. | Q6 |
| read_until_fails_at_eof | H | `read_until` past the end, through `host`. | Q6 |
| lent_buffer_outlives_the_pump | H | A lent `ReadBuffer` after the pump, through `host`. | Q6 |
| lent_buffer_keeps_unconsumed_bytes_for_the_next_pump | H | Unconsumed bytes across two pumps. | Q6 |
| buffers_per_stream_are_lent_and_forgotten_at_the_close | H | The pump forgets a stream's buffer at its close. | Q6 |
| consumed_bytes_are_compacted_before_growing | U | `ReadBuffer` alone, no pump. Overlaps src/buffer.rs consumed_bytes_make_room_without_growing, which checks the room but not the bytes kept. | src/buffer.rs, merged with that test |
| consuming_past_the_end_saturates | U | `ReadView::consume` alone. | src/buffer.rs |
| consuming_advances_the_view | U | `ReadView` alone. | src/buffer.rs |
| a_removed_stream_starts_over | U | `ReadBuffer::remove` alone. | src/buffer.rs |
| the_pump_lends_its_buffers_and_answers_directly | H | `Answer::lend`, step by step inline. | Q6 |
| a_failed_read_keeps_the_host_error_whole | H | `Answer::fail` keeps the host's error, inline. | Q6 |
| an_interrupted_read_consumes_nothing | H | Inline. | Q6 |
| a_full_buffer_fails_the_read | H | Inline. | Q6 |
| failures_of_every_kind_reach_the_coroutine | H | `Answer::fail` for every fallible request, inline. | Q6 |
| completed_with_a_request_in_flight | H | Pump misuse panics, inline. | Q6 |
| resume_after_completion | H | Pump misuse panics, inline. | Q6 |
| closing_a_stream_through_a_lent_buffer_forgets_its_bytes | H | Through `host`. | Q6 |
| a_failed_close_still_forgets_the_stream | H | Inline. | Q6 |
| read_until_completes_on_buffered_bytes_without_a_read | H | Through `host`. | Q6 |
| peek_lends_without_reading | H | Through `host`. | Q6 |
| read_until_on_an_ended_stream_fails_without_a_read | H | Through `host`. | Q6 |
| read_until_on_an_empty_buffer_reads_at_once | H | Poll count through `host`. | Q6 |
| a_vocabulary_without_reads_runs_over_no_buffer | H | `ReadBufferNone`, inline. | Q6 |
| a_peek_over_no_buffer_sees_an_empty_view | H | Inline. | Q6 |
| a_read_over_no_buffer_fails_as_a_full_buffer | H | Inline. | Q6 |
| an_end_of_stream_over_no_buffer_ends_the_read | H | Inline. | Q6 |
| a_message_seen_by_a_wait_is_dropped_whole | H | Through `wake_with`. | Q6 |
| stream_bytes_left_by_a_wait_end_the_next_one | H | Through `wake_with`. | Q6 |

### tests/soundness.rs (run under Miri in CI)

Driver: `echo` (lines 360-389, 30 lines) for the end-to-end cases; every misuse case resumes inline. `relay` and `ping` are a layer and a coroutine, the code under test.

| Test | Cat. | Reason | Target |
| --- | --- | --- | --- |
| cloned_waker_outlives_the_pump | H | Waker misuse panics, inline. | Q6 |
| borrowed_waker_in_another_context | H | Same. | Q6 |
| borrowed_waker_shared_by_two_threads | H | Same, two scoped threads. | Q6 |
| foreign_future | H | A pending future asking nothing. | Q6 |
| another_vocabulary | H | A request of another vocabulary. | Q6 |
| two_requests_in_flight | H | One slot, two requests. | Q6 |
| peek_behind_a_request_in_flight | H | Slot overwrite refused. | Q6 |
| peek_or_read_behind_a_request_in_flight | H | Same, through `read_until`. | Q6 |
| dropped_pump_mid_request | H | Nothing dangles. | Q6 |
| reply_never_read | H | Inline. | Q6 |
| resume_without_reply | H | Inline. | Q6 |
| reply_of_another_kind | H | Inline. | Q6 |
| endless_peer_fills_the_buffer | H | The buffer limit, inline. | Q6 |
| coroutine_direct | H | Through `echo`. | Q6 |
| coroutine_through_a_layer | H | Through `relay` and `echo`. | Q6 |
| layers_do_not_copy_their_inner_coroutine | H | Future sizes, through `echo`. | Q6 |
| panic_inside_the_poll | H | Inline. | Q6 |
| request_abandoned_within_its_poll | H | Inline. | Q6 |
| request_leaked_within_its_poll | H | Inline. | Q6 |
| view_lent_to_a_request | H | Inline. | Q6 |
| reply_handed_to_a_peek | H | Inline. | Q6 |
| peek_resumed_without_a_view | H | Inline. | Q6 |
| peek_or_read_resumed_without_a_reply | H | Inline. | Q6 |
| view_never_read | H | Inline. | Q6 |
| completed_with_a_peek_in_flight | H | Inline. | Q6 |
| completed_with_a_peek_or_read_in_flight | H | Inline. | Q6 |
| another_vocabulary_aligned_wider | H | Inline. | Q6 |
| slot_written_while_another_thread_reads_its_header | H | Inline, a scoped thread. | Q6 |
| reply_of_another_kind_handed_to_a_peek_or_read | H | Inline. | Q6 |
| a_peek_or_read_takes_a_view_or_a_read | H | Inline. | Q6 |
| unread_bytes_handed_to_a_peek | H | Inline. | Q6 |
| view_lent_to_a_wait | H | Inline. | Q6 |
| wait_resumed_without_a_reply | H | Inline. | Q6 |
| unread_bytes_never_read | H | Inline. | Q6 |
| a_wait_asked_through_ask_takes_unread_bytes | H | Inline. | Q6 |
| a_request_with_unread_handles_and_no_wake | H | Inline. | Q6 |
| waits_answered_from_unread_bytes_and_by_the_host | H | Inline, directly and through a layer. | Q6 |

### tests/run.rs

Drivers: `Host` (lines 50-111, 62 lines) with `run_once` (lines 136-144), an async `Pump` loop over one stream fed from a shared `Wire`; `Streams` (lines 380-475, 96 lines) with `streams_once` (lines 496-504), the same over several streams. Both resume the pump in process: hand drivers.

| Test | Cat. | Reason | Target |
| --- | --- | --- | --- |
| a_run_dropped_mid_command_refuses_the_next | H | Through `Host`. | Q6 |
| a_completed_run_leaves_the_stream_in_step | H | Through `Host`. | Q6 |
| a_new_stream_runs_again | H | Through `Host`. | Q6 |
| a_refused_run_sees_no_byte_left_by_the_dropped_one | H | Through `Host`. | Q6 |
| requests_touching_no_stream_reach_the_host | H | Inline over `Clock`. | Q6 |
| a_pump_nested_in_an_answer_runs | H | Inline. | Q6 |
| a_pump_never_resumed_marks_nothing | H | Inline. | Q6 |
| a_run_unwound_mid_command_marks_the_buffers | H | Inline, a panic. | Q6 |
| a_run_dropped_mid_reply_refuses_only_its_stream | H | Through `Streams`. | Q6 |
| a_run_dropped_after_a_close_marks_only_its_open_streams | H | Through `Streams`. | Q6 |
| a_run_touching_too_many_streams_is_refused_until_one_closes | H | Through `Streams`. | Q6 |
| a_dropped_wait_marks_every_stream_it_watched | H | Inline with `wait_on`. | Q6 |
| a_close_run_through_the_pump_brings_its_stream_back_in_step | H | Inline. | Q6 |
| a_pump_dropped_with_its_close_unanswered_forgets_the_stream | H | Inline. | Q6 |

### tests/macros.rs

Every pump is resumed inline; `relay!` (a layer, the code under test) and `EmptySpare` (lines 252-288, 37 lines, a `HostBuffers` giving an empty spare: a buffer of the test, not a host) are its helpers.

| Test | Cat. | Reason | Target |
| --- | --- | --- | --- |
| a_group_travels_in_one_variant | H | Inline. | Q6 |
| take_picks_plain_grouped_and_gated_entries | U | `Yields::wrap` and `take` generated by `vocab!`, no pump. | src/vocab.rs test module, with a group of test requests there |
| forward_skips_a_gated_out_entry | H | Inline, through `relay!`. | Q6 |
| forward_answers_buffer_full_to_the_inner_read | H | Same. | Q6 |
| forward_takes_an_empty_spare_for_a_full_buffer | H | Same, over `EmptySpare`. | Q6 |
| forward_closes_the_layer_buffer_and_passes_errors_up | H | Same. | Q6 |
| a_close_failed_below_still_forgets_the_layer_buffer | H | Same. | Q6 |
| forward_passes_time_down | H | Same. | Q6 |
| a_group_request_answered_with_another_variant | H | Misuse panics, inline. | Q6 |
| a_layer_answers_its_inner_peeks | H | Inline. | Q6 |
| layers_in_turn_keep_the_unread_bytes_of_their_stream | H | Inline. | Q6 |

### tests/nesting.rs

Driver: `peer` with `Peer` (lines 76-132, 57 lines), a `Pump` over `Lay` sending canned bytes in chunks, a read past them answered `Interrupted`: a hand driver despite its name. `relay_any` and `relay` (lines 46-74) are layers, the code under test.

| Test | Cat. | Reason | Target |
| --- | --- | --- | --- |
| a_forwarded_read_takes_the_bytes_left_below_first | H | Through `peer`. | Q6 |
| a_second_reply_left_below_is_read_without_the_peer | H | Through `peer`. | Q6 |
| three_layers_deep_lose_nothing_whatever_the_chunking | H | Through `peer`, every chunking. | Q6 |
| an_upgrade_over_unread_bytes_is_refused | H | Through `peer`. | Q6 |
| a_forwarded_upgrade_over_bytes_left_below_is_refused | H | Through `peer`. | Q6 |
| a_clean_upgrade_crosses_the_layers | H | Through `peer`. | Q6 |
| the_end_of_the_stream_crosses_the_layers | H | Inline. | Q6 |
| a_relay_is_written_once_for_any_vocabulary | H | Through `peer`. | Q6 |
| a_coroutine_through_layers_stays_send | H | A `Send` bound on layers built with `relay`; nothing runs, it goes where the file goes. | Q6 |

### tests/layers.rs

Driver: `peer` with `Peer` (lines 124-212, 89 lines), the same shape as nesting's plus a fault at a chosen request: a hand driver. `relay` and the `xor` cipher layer (lines 50-122) are the code under test.

| Test | Cat. | Reason | Target |
| --- | --- | --- | --- |
| data_riding_with_a_reply_crosses_two_layers | H | Through `peer`. | Q6 |
| a_cipher_between_relays_whatever_the_chunking | H | Through `peer`, three chunkings. | Q6 |
| failures_cross_three_layers_and_stop_there | H | Through `peer`, a fault at each request. | Q6 |
| a_close_forgets_the_stream_at_every_level | H | Inline over lent buffers. | Q6 |

### tests/groups.rs

| Test | Cat. | Reason | Target |
| --- | --- | --- | --- |
| a_group_forwards_from_a_vocabulary_embedding_it | H | The `frozen` layer (lines 37-55) under an inline pump. | Q6 |

### tests/allocations.rs (ruling 9)

A counting `#[global_allocator]` (lines 32-102, 71 lines): the binary stays alone in tests/. Drivers: `host` (lines 116-141), `answer_every` (lines 185-215), `answer_messages` (lines 378-398).

| Test | Cat. | Reason | Target |
| --- | --- | --- | --- |
| a_write_allocates_its_bytes_once | G | By hand, `host`. | keep |
| no_request_but_a_write_allocates | G | By hand, `answer_every`. | keep |
| no_read_buffer_allocates_nothing | G | By hand, inline. | keep |
| a_layer_forwards_without_allocating | G | By hand, `answer_every` over a layer. | keep |
| a_read_buffer_holds_no_more_than_its_limit | G | `flood` on the buffers alone. | keep |
| a_message_allocates_nothing | G | By hand, `answer_messages`. | keep |
| a_wait_on_unread_bytes_allocates_nothing | G | By hand, inline. | keep |
| a_catalogue_run_allocates_nothing | G | Through `app!` over two test modules, `clock::Fixed` (lines 467-516) and `stamp::Stamper` (lines 518-576): the catalogue's own run and nested front, the subject, cannot be reached by hand. | keep as Q1 rules; under Q1 B it moves to a host crate with real time modules |

### tests/app.rs

Every test but one runs on a catalogue of test modules (see Test-only code). The subject is `app!`, `Run` and `with_buffers`: dispatch to slots, fronts nesting a run, module views and their lifetimes, overrides, `#[cfg]` lines, out-of-step marks across runs.

| Test | Cat. | Reason | Target |
| --- | --- | --- | --- |
| a_library_coroutine_runs_on_the_catalogue | F | `direct`: `stream_proxy` and `env_none`. | Q1 |
| a_connect_goes_through_the_module_front | F | `proxied`: the front of `stream_proxy` nested on the catalogue. | Q1 |
| an_overridden_module_answers_in_its_slot | F | Two catalogues differing by one module. | Q1 |
| a_module_borrows_its_sink | F | `notify_sink` borrowing from the configuration. | Q1 |
| a_failed_request_and_the_coroutine_goes_on | F | `notify_sink` with no sink. | Q1 |
| a_catalogue_borrowing_nothing_builds_from_any_configuration | F | `bare`: `env_none`. | Q1 |
| an_app_owning_its_views_outlives_its_configuration | F | `shared`: `env_shared`, an `App<'static>`. | Q1 |
| a_shared_view_and_a_borrowed_one_build_one_app | F | `mixed`. | Q1 |
| closing_a_stream_clears_its_out_of_step_mark | F | A panicking `StreamPeer` read, then a close through `Run`. | Q1 |
| an_application_sizes_the_read_buffers | F | `App::buffers` replaced. | Q1 |
| buffers_moved_into_the_app_lose_their_mark_on_a_panic | F | The misuse `with_buffers` guards against. | Q1 |
| a_run_over_borrowed_buffers_keeps_its_mark_on_a_panic | F | `with_buffers` and a panic. | Q1 |
| unread_bytes_cross_apps_through_borrowed_buffers | F | Two `App`s over one session's buffers. | Q1 |
| one_module_owns_every_stream_of_its_slot | F | `whole`: `stream_table`. | Q1 |
| a_catalogue_line_follows_its_cfg | F | `gated`: `env_map` on, a line off, the generated types matched exhaustively. | Q1 |
| a_catalogue_gated_out_whole_runs_what_asks_nothing | U | `gated_out`: no module at all, a coroutine asking nothing. | src/app.rs test module |
| a_layer_forwards_its_requests_into_the_catalogue | F | `proxied`, an inner pump forwarding into `Run`. | Q1 |

### tests/app_async.rs

| Test | Cat. | Reason | Target |
| --- | --- | --- | --- |
| an_async_catalogue_runs_a_fronted_connect | F | `tokio_like`: `stream_async` and `env_async`, the front boxed per run. | Q1 |
| an_async_catalogue_line_follows_its_cfg | F | `gated`: `env_async` on, a line off. | Q1 |
| a_dropped_run_marks_its_stream_until_closed | F | A run dropped mid-read on `stream_async`. | Q1 |
| a_dropped_run_over_borrowed_buffers_marks_them | F | Same over `with_buffers`. | Q1 |

### tests/run_traits.rs

| Test | Cat. | Reason | Target |
| --- | --- | --- | --- |
| a_library_command_runs_on_a_blocking_catalogue | F | `run_traits!` commands on `app!` over `stream_echo`. | Q1 |
| a_library_command_runs_on_an_async_catalogue | F | Same on `app_async!`. | Q1 |
| a_command_runs_as_the_runner_would_run_it | F | A command and `Run::run` reach the same module. | Q1 |
| a_library_command_runs_over_borrowed_buffers | F | Through `with_buffers`. | Q1 |
| a_library_command_runs_async_over_borrowed_buffers | F | Same, asynchronous. | Q1 |

### tests/readme.rs

| Test | Cat. | Reason | Target |
| --- | --- | --- | --- |
| readme_shows_the_hello_example | U | A text check of README.md against examples/hello.rs, no I/O. | src/lib.rs test module; question Q4 |

## Test-only code

Production code: none. The one `#[cfg(test)]` site (src/buffer.rs line 396) opens the test module closing the file. The `#[doc(hidden)]` items (src/driver.rs line 220 `Peek::new`, src/app.rs lines 94, 246 and 278, src/vocab.rs line 237) serve the macros and `Io`, not tests.

Test modules standing in for a host inside a catalogue (F under ruling 2), 716 lines:

| File | Lines | Module | What |
| --- | --- | --- | --- |
| tests/app.rs | 37-114 | `peer::StreamPeer` | the plain stream host behind `stream_proxy`, canned reads |
| tests/app.rs | 116-213 | `stream_proxy` | a stream module with a front routing through a line proxy named by `PROXY` |
| tests/app.rs | 215-257 | `env_map` | an environment from the configuration's pairs |
| tests/app.rs | 259-293 | `env_none` | an empty environment |
| tests/app.rs | 295-347 | `notify_sink` | notifications into a borrowed sink |
| tests/app.rs | 349-415 | `stream_table` | every stream of the slot from one handle table |
| tests/app.rs | 444-486 | `env_shared` | an environment from a shared view |
| tests/app_async.rs | 29-121 | `stream_async` | an async stream module, pending once per request, with a front |
| tests/app_async.rs | 123-171 | `env_async` | an async environment |
| tests/run_traits.rs | 75-138 | `stream_echo` | an echo stream module, blocking and async |
| tests/allocations.rs | 467-516 | `clock::Fixed` | a clock at 42 s |
| tests/allocations.rs | 518-576 | `stamp::Stamper` | a front asking the clock |

Shared test code: tests/common/mod.rs (825 lines), the test request domain every binary includes (`mod common;`). It is no host and no fake: requests, their `Forward` impls, `TestAsk` and `TestAnswer`, what a request crate would publish. Its fate follows Q6 (question Q2).

Style, to fix while there: the catalogues write `io_free::app!` and `io_free::app_async!` inline (tests/app.rs, app_async.rs, run_traits.rs, allocations.rs), and tests/app.rs line 966 `io_free::vocab!`; the family task replacing inline-qualified `app!` covers them.

## Integration gaps

None inside io-free: it holds no I/O, and no real module can be a dev-dependency of the core. The catalogue against real modules is integration-tested in the host crates, each naming its own module in `app!`: io-time-std (a module replaced on the `App`), io-env-std, io-process-std, io-random-std (`app!` and `app_async!`), io-notify-dbus, io-fs-std, and io-net-std (a module with a front). Not covered there yet: `with_buffers` and `run_traits!` over a real module (io-http, io-jmap, io-managesieve and io-pim-discovery use `with_buffers` in their own tests, to recheck once their inventories are revised).

## Questions for the owner

- Q1, the 25 F rows (and the catalogue case of allocations.rs). Their modules are fakes by ruling 2's definition, yet the code under test is io-free's catalogue and no real module can be used here. A: keep them as the catalogue's unit tests, a test module being the canned reply of the catalogue's own run loop, as a hand driver answers a pump (proposed). B: delete them here and cover each behaviour in a host crate with its real module (fronts in io-net-std, views and overrides in io-env-std or io-time-std, `with_buffers` and dropped-run marks in io-net-std over a loopback peer), io-free's own CI then no longer checking its catalogue. C: A for the behaviours no host crate can show (cfg lines, view lifetimes, misuse of moved buffers), B for the rest.
- Q2 (family Q6): the 100 H tests stay in tests/, or move to src/. If they move, tests/common/mod.rs becomes one crate-private test module (src/tests.rs, say) shared by every test module of src/: a shared module of test requests, or one copy per test module (ruling 5 asks copies in applications only)?
- Q3: CONTRIBUTING.md names tests/soundness.rs, tests/nesting.rs and tests/layers.rs as the Miri and stacked-layer suites (its "Miri" section), and the header of tests/soundness.rs gives `cargo miri test --test soundness`. If Q2 moves them to src/, both texts change with them (`cargo miri test` over the whole crate stays as is).
- Q4 (family-wide, the 12 io-free crates): tests/readme.rs becomes a unit test closing src/lib.rs, or is deleted as a lint rather than a test.
