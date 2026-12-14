---
cairn: log
change: buffers-outlive-the-app
landed: 2026-12-14
---

# Read buffers outlive the App

Owner's rulings of 2026-12-14 on the proposal: option M, named `App::with_buffers(&mut buffers)` returning `AppWithBuffers<'r, 'a>`, the `App`'s own runs through it at the implementer's call, Android adopting it in the same change, neverest out of scope.

`app!` and `app_async!` generate, in `@catalogue`, `AppWithBuffers { modules: &'r mut AppModules<'a>, buffers: &'r mut ReadBuffers }` and `App::with_buffers`, which builds no `App`: it borrows the `App`'s modules and the caller's buffers. `@blocking` implements `Run` for it, `@async` `RunAsync` (over a private `async fn pump`). The pump loop lives there only: the `App`'s own `Run` and `RunAsync` split the `App` into its modules and buffers and run an `AppWithBuffers` over them, and the nested run of a front does the same over the buffers its answer lends (the asynchronous one still boxed once per front run, now over a `dyn Future` where it held the front's concrete coroutine). Each arm keeps one pump loop, the same `Pump` over `&mut ReadBuffers` as before, so behaviour does not move. The `unused_assignments` allow on the asynchronous `nested` went with the loop it silenced: a catalogue gated out whole, expanded inside io-free where lints are not silenced and run blocking, asynchronously and over borrowed buffers, warns of nothing without it.

Docs: the `app!` doc gives both shapes, one long-lived `App` by default, and a per-call `App` over buffers the session keeps when a module borrows a resource for one call (a binding leaving the I/O to the host language), with an example; the `app_async!` doc, the src/run.rs header and the Applications section of src/lib.rs name it.

Tests, from prototype.diff without the `proto_` prefix: tests/app.rs `buffers_moved_into_the_app_lose_their_mark_on_a_panic` (the pattern this guards against, kept as its documented failure: the mark stays with the dropped `App`, the next run fails with `BufferFull` on the placeholder), `a_run_over_borrowed_buffers_keeps_its_mark_on_a_panic` and `unread_bytes_cross_apps_through_borrowed_buffers`; tests/run_traits.rs `a_library_command_runs_over_borrowed_buffers` and `a_library_command_runs_async_over_borrowed_buffers`. New: tests/app_async.rs `a_dropped_run_over_borrowed_buffers_marks_them`, a run over borrowed buffers dropped while its read waits, whose mark refuses the next call's `App` unseen by its host. The prototype's guarded swap (option B) was left out: it tested a guard written in the test, not io-free.

Counts per test binary, before and after: lib 9 and 9, allocations 8 and 8, api 29 and 29, app 14 and 17, app_async 3 and 4, groups 1 and 1, layers 4 and 4, macros 11 and 11, nesting 9 and 9, readme 1 and 1, run 14 and 14, run_traits 3 and 5, soundness 37 and 37: 143 passed before, 149 after, by default and with all features; doc tests 8 ignored before, 9 after (the new example). Miri: 149 passed under stacked borrows and under tree borrows, both with the symbolic alignment check. clippy `-D warnings` on all targets, by default and with all features, rustdoc `-D warnings`, cargo deny and cargo fmt clean.

Consumers moved: android (its change sessions-lend-their-buffers): `ImapSession::on_app` and `SmtpSession::on_app` run over `app.with_buffers(buffers)`, and the IMAP session reopens on io-free's mark. Every other consumer holds one `App` for its sessions and needs nothing; the change is additive, so nothing relocks but android.

Capabilities moved: vocabulary ("A run may borrow read buffers kept out of the App" added; "An application declares its catalogue with app!" names `App::with_buffers`).
