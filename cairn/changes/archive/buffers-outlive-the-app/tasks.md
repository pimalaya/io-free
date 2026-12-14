---
cairn: change
id: buffers-outlive-the-app
part: tasks
---

# Tasks

M, by the owner's rulings of 2026-12-14 (proposal, last section):

- [x] `app!` and `app_async!`: `AppWithBuffers` and `App::with_buffers` in `@catalogue`, its `Run` in `@blocking` and its `RunAsync` in `@async`; the `App`'s own runs and the nested run of a front go through it, one pump loop per arm.
- [x] Docs of the macros: one long-lived `App` by default, a per-call `App` over buffers the session keeps when a module borrows a resource for one call, and why; src/lib.rs and src/run.rs headers.
- [x] Tests from prototype.diff, renamed, without the `proto_` prefix; the moved-in case kept as the documented failure it guards against; the guarded swap (option B) left out; a dropped asynchronous run over borrowed buffers added.
- [x] Gate: fmt, clippy `-D warnings` all targets and features, tests, Miri in both aliasing models (the macros changed), cargo deny, rustdoc `-D warnings`, cairn/verify.sh.
- [x] Fold delta.md into cairn/spec/vocabulary.md, CHANGELOG (Unreleased, Added), log entry, archive.
- [x] android: `ImapSession::on_app` and `SmtpSession::on_app` over `app.with_buffers(buffers)`, no placeholder; the IMAP session reopens on `buffers.out_of_step(handle)`; `a_command_a_panic_cut_off_opens_the_connection_again` still passes; gradle unit tests; io-free path-patched until it is pushed (android's change sessions-lend-their-buffers).
- [ ] neverest (question 4): an owned body sink, one `App` per connection, its two `mem::replace` gone. Out of scope by the owner's ruling of 2026-12-14, a cleanup for later.
