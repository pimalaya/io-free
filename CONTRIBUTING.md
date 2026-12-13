# Contributing guide

Thank you for investing your time in contributing to io-free.

Whether you are a human or an AI agent, read these in order before touching the code:

1. the [Pimalaya README](https://github.com/pimalaya) for what the project is and how its repositories stack;
2. the [Pimalaya CONTRIBUTING](https://github.com/pimalaya/.github/blob/master/CONTRIBUTING.md) guide, which chains to the shared architecture and guidelines;
3. the inline header documentation, starting with src/lib.rs: it is the architecture document of this crate;
4. the [cairn/](./cairn) folder for the development history and living plans (the Cairn convention: spec/, changes/, log/).

Everything below documents only what differs from the Pimalaya standards.

## Cairn

This repository follows [Cairn](https://github.com/pimalaya/cairn): a living spec, reviewable change proposals and a dated log, kept next to the code. Non-trivial work starts with a change folder under cairn/changes, and nothing behavioural is done until its delta is folded into cairn/spec and an entry is appended to cairn/log. The activation stanza is [AGENTS.md](./AGENTS.md).

Every io- protocol crate is written on this core, so a behaviour change here reaches all of them at once: name the consumers it moves in the proposal.

## No features

The crate has no cargo feature: it is no_std with alloc, and pulls no crate a feature could gate. There is a single build to check.

## Miri

Every `unsafe` of the crate lives in src/driver.rs, and its invariants are checked by tests/soundness.rs, which reproduces each misuse reachable from safe code. Any change to the driver, the pump or the generated code runs the whole suite under Miri, with both aliasing models, from the nightly `fuzz` devShell of the flake, which carries the `miri` and `rust-src` components. The symbolic alignment check makes an access aligned by luck fail every run, not some:

```sh
nix develop .#fuzz --command env MIRIFLAGS=-Zmiri-symbolic-alignment-check cargo miri test
nix develop .#fuzz --command env MIRIFLAGS="-Zmiri-tree-borrows -Zmiri-symbolic-alignment-check" cargo miri test
```

## Layers

tests/nesting.rs and tests/layers.rs stack layers (relays, a cipher answering reads and writes itself) up to three deep against a peer that sends what it has once, then answers any further read as a stall, as a socket blocks. A host handing every read some bytes hides a layer waiting on a silent peer, so a change to `forward`, the pump or the buffers keeps both green, under Miri too. Every layer takes its inner coroutine pinned by its caller (`Pin<&mut F>`), as the Layers section of src/lib.rs shows. Each io- protocol crate keeps one test of its own driving a whole session through stacked layers against such a peer, its upgrade to TLS included (io-smtp: tests/nesting.rs).

## Coverage

The suite aims at full line coverage, measured with tarpaulin from the devshell; .tarpaulin.toml keeps cairn/ and fuzz/ out of the figure, since cargo test compiles neither:

```sh
cargo tarpaulin --all-features --engine llvm --out Stdout
```

## Allocations

The driver and the pump allocate nothing per request, whatever the request (what a request carries is its own crate's allocation), and no buffer filled from a peer holds more than its limit. tests/allocations.rs checks both on test requests with a global allocator counting per thread (allocations, reallocations, peak live bytes), which needs no dependency. A change that allocates on a request path, or a new buffer fed by a peer, extends it.

Every protocol crate on the core carries a tests/allocations.rs of its own built the same way: no allocation for reads and peeks, one per write chunk, a peak heap bounded by a chunk on its bulk paths, and a capacity bounded by its configured limit for every buffer a peer fills.
