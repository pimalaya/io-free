---
cairn: change
id: buffers-outlive-the-app
status: landed
created: 2026-12-14
---

# Read buffers outlive the App

## Why

On 2026-12-14 the Android bridge was found reusing an IMAP session after a panic with a `ReadBuffers::new(0, 0)` placeholder in place of its read buffers (fixed in the bridge, android 55f62594). The owner asked for a long-lived `App` instead, then whether the fix belongs in io-free so that others benefit, and for a thorough report before deciding. This is that report; nothing is decided yet.

## Findings

### Who keeps a stream longer than its App

Every application of the family holds one `App` for the life of its sessions (40 `App<'static>` fields across himalaya, cardamum, calendula, carillon, ortie and neverest), its modules owning their views through `Arc`. Two places build an `App` per call while the stream it runs on lives longer:

- android, rust/src/mail/imap.rs `ImapSession::on_app` and rust/src/mail/smtp.rs `SmtpSession::on_app`: the net module borrows the JNI frame's transport (`Wire<'a>` over `JniHost`, which holds the call's `Env<'local>`), so the `App` cannot outlive the native call, and the IMAP session spans many calls.
- neverest, src/imap/host.rs `ImapHost::run`: the body module borrows the store's body sink for one command (`&'b mut dyn BodyHost`), so the `App` lives one command, and the connection spans the sync.

Both keep what must outlive the `App` outside it and move it in and out around each command: the read buffers (unread bytes and out-of-step marks), and in neverest the net module with its sockets, each through `mem::replace` with a placeholder.

### What breaks

io-free's own rule, from pump-out-of-step (cairn/changes/archive/pump-out-of-step/proposal.md): the out-of-step mark lives with the buffers, which live as long as the stream; a host giving a pump buffers of its own is not covered. The move-in, move-out pattern follows the rule only while nothing unwinds between the two moves. An unwind (a panic caught above, or an async run dropped mid-way) skips the move back: the mark the pump's `Drop` sets stays with the dropped `App`, and the session keeps the placeholder.

The prototype's `proto_a_moved_in_buffer_loses_its_mark_on_a_panic` shows it: after the panic the session's buffers carry no mark, and the next run fails with `BufferFull` on the placeholder. That failure is an accident of the placeholder's zero capacity: a placeholder able to read would have let the next command read the late reply as its own, the mark being lost.

### Who is exposed today

- Android alone. Its release profile unwinds (no `panic = "abort"` in rust/Cargo.toml), the native calls catch panics (rust/src/ffi.rs), and the session Java holds survives. Fixed in the bridge by 55f62594 (the session flag stays set while a command runs).
- neverest is not: every CLI of the family builds its release with `panic = "abort"` (himalaya, neverest, ortie, cardamum, calendula, carillon), so a panic ends the process with its sessions. Debug and test builds unwind, and no test panics there.
- No asynchronous consumer: `app_async!` is used by io-notify-zbus, tests and examples only, none holding buffers outside its `App`.

### Why not a long-lived App on Android

The net module would have to own its transport for the session's life: a `JavaVM` and a `GlobalRef` to the Java transport, the `JNIEnv` fetched on each transport call. It reverses a decision written in rust/src/mail/session.rs ("No JNI reference (a local one dies on return, a global one leaks)"), the per-call parts of the `Client` (the offline driver, the throttle state) would need the same treatment, and nobody else gains from it. What the session needs to keep is the stream's state, not the `App`.

### What io-free already does

- The engine runs on modules plus borrowed buffers: `Run::pump` destructures the `App` into `modules` and `buffers` and pumps over `&mut ReadBuffers`, and `AppModules::dispatch` takes an `Answer<'_, AppVocab, &mut ReadBuffers>`. `Pump` is generic over `B: HostBuffers`.
- `ReadBuffers::new` allocates nothing (two empty `Vec`), so an `App` whose own buffers go unused costs nothing for them.
- A library's extension traits (`run_traits!`) are implemented for every `Run` whose vocabulary has the library's capability, so any runner with the right vocabulary gets every command.

### What Pimalaya Linux says

The Linux client (linux, branch `coroutine-v2`, still on io-free-hosts, discovery its one connector) is the next application to gain long-lived sessions, so it was read as the test of the question. It does not need M:

- One `App` per worker thread, built from an `Arc<AppConfig>`, living as long as the worker (cairn/spec/hosts.md, "Catalogues block on worker threads"; src/app.rs): Himalaya's shape, buffers inside the `App` for its whole life.
- Cancellation is a flag the worker reads, never a dropped future, and an interrupted worker drops its whole host, buffers with it (cairn/changes/coroutine-v2/proposal.md, "Cancellation"); its release builds with `panic = "abort"`. Nothing of a stream survives its `App`.
- Its future connectors implement io-pimdir's `PimdirRemote`, whose three verbs return owned values (io-pimdir src/remote.rs:575), so no verb lends the `App` a resource for one call. The one place it could, streaming bodies to disk as neverest does, has an owned form: io-imap's body module holds its sink by value (`ImapMessageBodies<S>`, `S: Default`), which the Android bridge already uses (it sets the directory and takes the files back), so a long-lived `App` can stream bodies too.

This also reframes neverest: its per-command `App` comes from its own choice of a borrowed sink (`BodySlot { host: Option<&'b mut dyn BodyHost> }`), not from a constraint. An owned sink would let it hold one `App` for the connection and drop its two `mem::replace`. Android is then the only consumer whose per-call `App` is forced, by the JNI frame.

## Options

| Option | Unwind and cancel safe | io-free API | Consumers to change | Cost |
| --- | --- | --- | --- | --- |
| A. Status quo, each binding fixes its own | by hand (Android done) | none | none | the pattern stays, each new binding meets it |
| B. `App::lend_buffers(&mut buffers, f)`, a `Drop` guard swapping in and back | yes | one generated method | adopters | awkward in async (a closure returning a future borrowing its argument) |
| C. `App::buffers` becomes `Buffers<'a>`, owned or lent | yes | breaking field type | 30 `app.buffers = ReadBuffers::new(..)` sites in about 20 repos | a branch per buffer access, one lifetime for views and buffers |
| D. `App<'a, B: HostBuffers = ReadBuffers>` | yes | new type parameter | adopters | dispatch, nested runs and every module's `serve` compiled once per `B` (code size, not measured) |
| E. Long-lived `App` on Android (JNI global references) | n/a | none | android | reverses the bridge's JNI rule, helps no one else |
| F. `Module` and `Serve` for `&mut M` (lend a module) | yes, for the module | blanket impls | neverest | solves module state, not buffers; nobody needs it today |
| M. `App::on(&mut buffers)` returning a runner over the modules and the borrowed buffers, implementing `Run` and `RunAsync` | yes, by construction | one generated type, one method, two impls (additive) | adopters | none measured: the runner pumps over the same `&mut ReadBuffers` as `App` does |

### M in detail

```rust
let mut session = ReadBuffers::new(READ_BUFFER_SIZE, READ_BUFFER_LIMIT);

// one native call, one App, the session's buffers borrowed
let mut app = App::new(&wire);
let greeting = app.on(&mut session).imap_greeting_get(imap)?;
```

`AppOn` (name to settle) is `{ modules: &mut AppModules, buffers: &mut ReadBuffers }`; its `Run::pump` is the `App`'s loop over the borrowed buffers. Nothing moves, so nothing can be left behind: the pump's `Drop` marks the session's buffers directly, during an unwind or when an async run is dropped. The `App`'s own `Run` can delegate to it, leaving one pump loop in the macro.

What it does not do:

- It lends buffers, not modules. neverest would still move its net module (harmless while its releases abort); Android's per-call net module state (the carry-over of a whole throttled answer) still dies with each call, which holds because an IMAP read never takes more than it asked.
- It leaves a session's reconnection to the session: the mark is per handle, so Android's IMAP session would check `buffers.out_of_step(handle)` before a command in place of its own flag (its handle is `Handle(0)`, the first stream each call's net module opens).
- It gives one `App` two ways to run, its own buffers or lent ones. A session mixing them would lose its unread bytes; typing the session's closures on the runner (`impl FnOnce(&mut AppOn<'_, '_>, ..)`) keeps the own buffers out of reach.

## Where M pays

M pays where a module needs a resource valid for one call only, while the stream outlives the call, and where turning that resource into an owned one costs something. Two conditions make it urgent: the boundary catches panics (the session survives them), or runs are dropped futures (cancellation is common).

| Environment | The per-call resource | Its owned escape and what it costs | Panics or drops |
| --- | --- | --- | --- |
| JNI (Android, today) | `JNIEnv<'local>` and local references | `JavaVM` plus `GlobalRef`, a thread attach per call, against the bridge's rule | panics caught at each native call |
| Python (PyO3) | `Python<'py>`, `Bound<'py, T>` | `Py<T>` and taking the GIL again on each transport call | a panic becomes `PanicException`, the session object survives |
| Node (napi-rs) | `Env`, scoped `JsObject` handles | `Ref<T>` or a `ThreadsafeFunction`, every call hopping through the JS thread's queue | panics caught where a function opts in (`#[napi(catch_unwind)]`), else the process aborts |
| A C ABI (a libpimalaya.so for C, Qt, Swift hosts) | a `ctx` pointer the host passes per call | the host promising the pointer outlives the session | catching is the library's own duty |
| Async servers (tokio, axum), such as Pimalaya Server if it ever runs io-free client coroutines | a request's PostgreSQL transaction (`Transaction<'a>` over a pooled client) taking streamed bodies, an MCP request's progress and cancellation context | a channel to a writer task, a copy per body | a client going away drops the handler's future |
| Embedded, io-free being `no_std` (RTIC, `critical_section::with`, embassy's `Mutex`) | a peripheral or socket reachable inside a lock's closure or guard only | none without unsafe | embassy's `select` drops the run future on a timeout |

Not forced: UniFFI and Swift (callback objects are `Arc`), WASM with wasm-bindgen (`JsValue` handles are `'static`), GTK (objects are reference counted), and every CLI (owned views, `panic = "abort"`).

In the family today: Android alone; no Python or Node binding is planned, and the iOS builds are CI only.

Pimalaya Server, read on 2026-12-14 (server c5d56f5), needs M in one design only:

- Serving IMAP, SMTP and DAV involves no `App`: the server sessions of io-imap and io-smtp are bytes-in, bytes-out coroutines on their own, outside io-free (io-imap's `server` feature pulls no io-free, on `coroutine-v2` too), the socket and the buffer owned by one tokio task per connection (crates/server/src/imap/mod.rs `connection`), all dropped together when the client goes.
- Its client roles could move to io-free: the outbound relay (crates/server/src/relay.rs, SMTP written by hand over a tokio `TcpStream`) and the migration (crates/migrate, an MCP server calling Google and Microsoft through reqwest). Their natural shapes need no M: an `App` per relay task, or one kept in an import session between MCP calls, behind a lock, a request dropped mid-run marking that `App`'s own buffers in place. Each Postgres access takes a pooled client, which is owned (`pool.get()`, crates/server/src/imap/session.rs).
- The one design needing M: an import writing each batch of fetched messages into the request's transaction (`client.transaction()`, as crates/server/src/core/pim.rs writes), the body sink borrowing that `Transaction<'a>` while the provider connection stays open across batches. A sink owning a pooled client and opening its own transaction per batch avoids it.

The triggers to land M are then: a second binding of the first four rows, or the server choosing that transactional import.

## Recommendation

M, revised a second time on 2026-12-14 after the owner's reminder that io-free is a base for applications others build, not only the family's.

The family counts one forced consumer, but the question for a public core is what an integrator meets. A per-call `App` is forced exactly where a binding leaves the I/O to the host language: the platform's network stack on Android (and on iOS through a C ABI), Node's sockets or fetch, a Python object as transport or sink. That is the common shape of a mobile or scripting binding, since the platform keeps the proxies, the VPN, the certificate store and the radio. There the network's state (sockets, pools) lives on the host's side, and the read buffers are the only state of the stream left on the Rust side: M is exactly what such a binding lacks, and today it can only rebuild Android's `mem::replace` and its trap. Where the network lives in Rust (io-net-std), nothing is borrowed per call and the `App` lives long, as everywhere in the family; F (lending a module) is needed only by a binding mixing both, which an owned sink avoids.

So M lands before io-free 1.0, for its docs and spec to give an integrator both shapes from the start: one long-lived `App` by default, and a per-call `App` over buffers the session keeps when a module borrows a resource for one call. Android adopts it in the same change, as the reference binding: its two `on_app` run over `app.on(buffers)`, and its IMAP session reads io-free's mark in place of the flag of 55f62594.

What stays true of M: it is additive (no cascade, only Android relocks io-free), unwind and cancel safe by construction, cheaper than B, C and D, and the prototype shows it working blocking and async with a library's extension traits unchanged. Its cost is permanent API surface in the core (one generated type, one method, two impls) and a second way to run on one `App`, which a binding's types keep apart.

neverest is no reason for M: an owned body sink gives it one `App` per connection, a cleanup for later.

## Evidence

prototype.diff (beside this file) adds `AppOn` to the blocking and async arms of the macro of io-free 2783258+0492a3a and six tests, run on a scratch copy:

- tests/app.rs `proto_a_moved_in_buffer_loses_its_mark_on_a_panic` (today's pattern: mark lost, `BufferFull` after), `proto_a_guarded_swap_keeps_the_mark` (B), `proto_a_run_over_borrowed_buffers_keeps_the_mark` (M: mark kept, refused `OutOfStep`, cleared by a close), `proto_unread_bytes_cross_apps_through_borrowed_buffers` (M: bytes read past a reply wait in the session for the next call's `App`).
- tests/run_traits.rs `proto_a_library_command_runs_over_borrowed_buffers` and `proto_a_library_command_runs_async_over_borrowed_buffers`: `run_traits!` commands on the runner, blocking and async.

`cargo test --test app --test app_async --test run_traits`: 18, 3 and 5 passed (`app` its 14 tests and the four, `app_async` unchanged, `run_traits` its 3 and the two); `cargo clippy --all-targets -- -D warnings` clean. D, C and F were not prototyped; D's code size cost is reasoned, not measured.

## Open questions

1. M now, with Android as its first consumer in the same change?
2. Names: `App::on` and `AppOn`, or `App::lend` and `AppLent`?
3. Should `App`'s own `Run` go through the runner, one pump loop in the macro?
4. neverest's owned body sink: now as a cleanup, or later?

## Owner rulings, 2026-12-14

1. M lands now, Android adopting it in the same change as the reference binding.
2. Names: `App::with_buffers(&mut buffers)` returning `AppWithBuffers<'r, 'a>`. It builds no `App`: it borrows the `App`'s modules and the caller's read buffers, and implements `Run` (`app!`) or `RunAsync` (`app_async!`).
3. The `App`'s own `Run` and `RunAsync` may go through the same pump, one loop per arm of the macro, if it stays simple and behaviour-identical: the implementer's call. Done: the `App` lends its own buffers to an `AppWithBuffers` and runs it, and the nested run of a front does the same over the buffers its answer lends, so each arm keeps one pump loop.
4. neverest is out of scope: its owned body sink stays a cleanup for later.
