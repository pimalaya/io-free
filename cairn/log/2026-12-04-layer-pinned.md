---
cairn: log
change: layer-pinned
landed: 2026-12-04
---

# A layer takes its coroutine pinned

Layers took their inner coroutine by value and pinned it in their own body, so rustc stored it twice and each level doubled the future below: `[136, 656, 1696, 3776, 7936]` bytes under 0 to 4 relays. The Layers section of src/lib.rs now documents `inner: Pin<&mut F>`, pinned by the caller and handed to the pump as is, over a buffer the caller lends, and says why. The soundness relay and the `relay!` of the macro tests take that shape and keep their lent buffer; the layers of tests/nesting.rs and tests/groups.rs take it too, each caller pinning every level before nesting it. A guard test runs a coroutine holding 4 KiB through two layers, each under 1 KiB; with a by-value relay one layer alone weighs 8928 bytes.

No API changed. io-smtp moved its soundness relay, the `relay` and `xor` layers of its tests/nesting.rs and its `std_jmap_levels` example; the IMAP port's test relay is left as is.

Capabilities moved: vocabulary (a layer takes its coroutine pinned).
