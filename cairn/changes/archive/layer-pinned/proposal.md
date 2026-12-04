---
cairn: change
id: layer-pinned
status: landed
created: 2026-12-04
---

# A layer takes its coroutine pinned

Every layer the crate showed (the soundness relay, the `relay!` of the macro tests, io-smtp's soundness relay and its `http_over_net` example) took its inner coroutine by value, `inner: F`, and pinned it in its own body. rustc keeps an `async fn` argument and the local it moves into in two slots, so each layer held its inner future twice and the size doubled at each level: `[136, 656, 1696, 3776, 7936]` bytes for a small coroutine under 0 to 4 relays, each level twice the one below plus 384. An `async move` block capturing the coroutine and `inner.await` double the same way. Nothing is on the heap, but a layered session spawned as a task grows its task allocation exponentially with depth. The night audit of 2026-12-03 measured it (nesting and allocation angles); the flat-io feasibility of io-smtp had listed "layers doubling future sizes" as open.

A layer now takes `inner: Pin<&mut F>`, pinned by its caller, and hands it to its `Pump` as is (`Pump::new` already takes a pinned future). Each level then costs its own pump, forward future and buffer: 392 bytes per relay level for the same coroutine, 1704 bytes for the whole stack at depth 4 against 7936. A caller needing an owned future, such as a spawned task, pins the inner coroutine inside its own `async` block.

A by-value convenience would need a pump owning and pin-projecting its future, which means `unsafe` beyond src/driver.rs: not proposed. The core ships no layer helper, so nothing in its API changes; if it ever does, the helper takes `Pin<&mut F>` from the start, since a by-value `F` in a published signature would bake the doubling in.

The layers the forward-peeks-below change added move too (`relay_any` and `relay` in tests/nesting.rs, `frozen` in tests/groups.rs), each caller pinning every level before nesting it. The layers keep the buffer the layer-buffer-lent change gave them: the soundness relay and `relay!` take it lent, and the Layers example of src/lib.rs takes `buffer: &mut ReadBuffer` from its caller.

Consumers: io-smtp moves its soundness relay, the `relay` and `xor` layers of its tests/nesting.rs and its `std_jmap_levels` example to the pinned shape. The IMAP port's test `relay` is left as is.
