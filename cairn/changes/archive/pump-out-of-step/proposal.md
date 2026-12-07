---
cairn: change
id: pump-out-of-step
status: landed
created: 2026-12-07
---

# The pump tells a run dropped mid-command

## Why

`RunGuard` (cairn/log/2026-12-06-run-guard.md) lets an async host tell that the run before was dropped in the middle of a command, its reply still on the stream. It is opt-in: no code of the family arms it (only the `XClientAsync::run` docs of io-smtp, io-imap and io-managesieve name it), and a host forgetting it, async or blocking and returning early, reads the late reply as its own. The owner's review of 2026-12-07 (point 3) asked its purpose and approved moving it into the pump, so that every host is covered.

## What

- `HostBuffers` carries an out-of-step flag, one per buffer set: `HostBuffers::out_of_step` reads it, `HostBuffers::set_out_of_step` writes it. Both are required: a buffer set without the flag would leave its host unprotected without a word. `ReadBuffer`, `ReadBuffers`, `ReadBufferNone` and `&mut B` implement them.
- A pump dropped once resumed and before its coroutine completed marks its buffers out of step, from a `Drop` impl on `Pump`; a pump never resumed, or completed, marks nothing, and no pump clears the flag. `Pump::new` only reads it.
- A pump started on buffers whose flag was set is refused: every request of its coroutine that touches a stream is failed by the pump, unseen by the host, with `NetError::Failed` whose source is `NetOutOfStep`; requests touching no stream (the clock, a program, files, a protocol's own requests) reach the host as before. The first one fails the run in practice, since a coroutine stops at a network failure mid-exchange; failing the later ones too keeps a coroutine absorbing the error from reading the late reply.
- A request says whether it touches a stream through a new `Request` hook, `Request::refuse`, `None` by default, which every network request implements (`NetRead`, `NetWrite`, `NetConnect`, `NetTlsUpgrade`, `NetClose`, `NetBind`, `NetSendTo`, `NetWait`). `vocab!` delegates to it (`Vocab::refuse`), groups included, like `Request::unread_handles`.
- src/run.rs, `RunGuard` and `RunDropped` go.

### The error

`NetError` has `TimedOut`, `Interrupted`, `BufferFull`, `Eof` and `Failed`. `Interrupted` means the host wants the coroutine to stop and says nothing of the stream; `Eof` is raised by `read_until` alone and reads wrong on a write; `TimedOut` invites a retry. A lost connection is a failure of the stream, which `Failed` carries with the host's error as its source. The pump has no host error, so it gives one of its own, `NetOutOfStep`, the way `Io::tls_upgrade` refuses with `TlsUpgradeUnread`: no variant is added, a host or a protocol matching `NetError` changes nothing, and a caller telling this case downcasts the source. The refusal allocates the `Arc` of `Failed`, once per refused request, on a path that ends the run.

### Hosts

- A host lending its buffers (`&mut`) to each pump on a stream, as the crate documents, is covered whatever runtime it uses: the flag lives with the buffers, as long as the stream. A layer lending its own buffer to its inner pumps is covered at its level too.
- A host giving each pump buffers of its own is not covered: the late reply is still on the wire, and fresh buffers know nothing of it. Its unread bytes die with each pump anyway, which the crate already documents as wrong for a stream.
- `ReadBufferNone` carries the flag too, at the cost of one `bool`: a vocabulary without stream requests refuses nothing, so the flag changes nothing there.
- `ReadBuffers` holds one flag for all its streams: a run dropped on one refuses runs on the others until the host recovers, since the flag cannot say which stream is out of step.
- A pump created and dropped without being resumed handed nothing to the host and marks nothing; a panic unwinding through a pump drops it, and marks.
- A pump nested in a live pump's answer over the same buffers (`Answer::buffers`) runs as usual. io-pim-discovery's std client, its CLI host and the Linux client's discovery host do so: their HTTP layer runs a `Net` pump over the buffers the `Discovery` pump lent its answer.
- A future leaked (`mem::forget`) never drops its pump, so it marks nothing: the one case the run guard covered that this does not.
- Since `Pump` implements `Drop`, its borrow of the buffers lasts until it goes out of scope: a host touching the buffers after its loop, the pump still in scope, gets a borrow error and reads them through `Pump::buffers` or drops the pump first.

### The first form, replaced the same day

The owner's lead had `Pump::new` set the flag and the pump clear it at completion. A sweep of the family's hosts found that it refuses every request of a pump nested in a live pump's answer over the same buffers (io-pim-discovery's HTTP steps): the nested pump cannot tell the mark of a live pump around it from the mark of a dropped one. Only the pump's own drop tells them apart, so the mark moved there.

### Recovery

A host recovers by giving up the stream: it closes it, opens a new one, removes the old stream's bytes (`HostBuffers::remove`) and clears the flag (`set_out_of_step(false)`). The next pump starts in step.

## Consumers

- neverest's src/http.rs implements `HostBuffers` for `Recorded`, a wrapper built per pump over the host's `ReadBuffers`: it gains the two methods, delegating to the buffers it wraps (a flag kept on the wrapper would die with it).
- The `XClientAsync::run` docs of io-smtp (src/client.rs), io-imap (src/client.rs) and io-managesieve (src/client.rs) name `RunGuard`: they can drop that sentence, the pump refusing by itself. No code uses `run::`.
- Four sites keep a pump in scope past a use of its buffers, a borrow error once `Pump` implements `Drop`, fixed by `drop(pump)` or a block: io-pim-discovery/src/cli/host.rs:136 and linux/src/discovery/host.rs:141 (a nested pump borrowing through the answer, then `answer.reply`), io-imap/examples/tokio_session.rs:122 and io-smtp/examples/tokio_session.rs:104 (the buffer moved into the returned session).
- Nothing else moves: a host's match, its answers and its buffers' use stay as they are.
