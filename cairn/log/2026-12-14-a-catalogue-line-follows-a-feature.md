---
cairn: log
change: a-catalogue-line-follows-a-feature
landed: 2026-12-14
---

# A catalogue line follows a feature

Owner's go of 2026-12-14: `app!` and `app_async!` accept one optional `#[cfg(..)]` in front of a catalogue line, so an application declares one catalogue whose modules follow its features, instead of a cfg'd copy of the whole catalogue per feature combination (Himalaya kept three, carillon three).

The macros repeat the line's cfg on everything the line generates: its `AppYield` and `AppOutput` variants, its arms in `unread_handles`, `handles`, `closes`, `refuse` and both `dispatch`, its `Slot` impl, its import check, its `AppModules` field and initialiser. A `where` predicate takes no `#[cfg]` (E0658, rust issue 115590, still unstable on rustc 1.99.1), so `App::new` bounds, for a gated line, an alias that always exists: a hidden `__app_views::<field>::View<'a>`, the module's view under the cfg and `()` otherwise, which any configuration builds. The predicate goes through an `(@view ..)` arm of `app!` in type position: a line without a cfg keeps its direct bound, so it resolves exactly as before, and only gated lines get an alias module. That module glob-imports the invoking one, as `vocab!`'s per-entry modules do, so a gated line's path may be a `crate::` path, an extern crate or any name of the invoking module; a `self::` or `super::` path, or a module local to a function body, does not resolve there. The brief planned every line through the alias module with absolute paths only; the family has about twenty `app!` calls with relative paths (io-free's own example `greet: polite;`, the domain crates' `canned`, config's tests, io-net-std's examples), which the split keeps working untouched.

The `Vocab` arms now match `*ask` with `ref` bindings, so a catalogue gated out whole (an uninhabited `AppYield`) still compiles. Such a catalogue, expanded in its own crate where lints are not silenced, warned of an unused `why`, `config` and `answer` and of a never-used `nested`; those generated functions carry the matching `allow`. A catalogue with one line left warned of nothing. A field names one line: a module picked by feature stays a Rust module re-exporting the right `Module` and `Slot` (Himalaya's `crate::app::fs`).

Tests: 140 passed before, 143 after, with all features and by default (8 ignored doc tests both times). New: a catalogue with a line under `cfg(all())` named through an import and a line under `cfg(any())` naming no module, taken apart by exhaustive patterns (no field, no variant) and probed for its slots, and a catalogue gated out whole running a coroutine asking nothing (tests/app.rs); an `app_async!` catalogue with a gated line (tests/app_async.rs). Miri: 143 passed in both aliasing models. Himalaya's committed tree, its three catalogues collapsed into one gated one and io-free path-patched, passes clippy on `rustls-ring,maildir`, `rustls-ring,imap`, `rustls-ring,jmap` and all features, and its tests with all features.

Consumers moved: none; Himalaya and carillon may collapse their catalogues.

Capabilities moved: vocabulary (an application declares its catalogue with app!).
