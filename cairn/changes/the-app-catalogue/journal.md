---
cairn: change
id: the-app-catalogue
part: journal
---

# Journal

Run of the plan from 2026-12-09, autonomous (owner: "va en autonomie à travers le plan en entier, commit au fur et à mesure"). Nothing is pushed: every commit below is local. The push order at the end is io-free first, then io-socks (once its GitHub repository exists), io-free-hosts, io-http, the other libraries, applications, each relocked on the pushed revisions.

## Commits

- io-free 17b1daf: out of step per stream.
- io-free dabf772: the app catalogue (`app!`, `app_async!`, `run_traits!`, `NetOpen`, `EnvGet`, `NotifySend`, `Time` group, `App::close`). 168 tests, Miri clean in both aliasing models.
- io-socks a023914: new local repository (no remote), carved out of io-proxy f10aff8. Its Cargo.lock points at a path snapshot of io-free: relock once io-free is pushed.

## Lead decisions on the phase 2 open questions

- MSRV 1.87 for precise capturing in `front`: kept (the family sits at 1.87 to 1.92).
- The async marker is the macro name, `app_async!`: kept (one line form in the body).
- `App::close` with its `for<'x>` bound: kept.
- Buffers: `App::buffers` is public, defaults 4 KiB growing to 1 MiB; an application with large replies (IMAP) sets its own before the first run.
- `run_traits!` takes one capability trait as its bound: kept, libraries already declare `*Io` traits.
- Names `run_traits!`, `READ_CAPACITY`, `READ_LIMIT` kept; `app::Boxed` is doc-hidden.

## Local builds before the push

Manifests keep their git pins (`[patch.crates-io]`); local builds pass `--config 'patch.crates-io.io-free.path="/home/soywod/code/pimalaya/io-free"'`. io-socks is patched by path in io-free-hosts until its repository exists.
