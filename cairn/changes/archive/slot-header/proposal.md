---
cairn: change
id: slot-header
status: landed
created: 2026-12-04
---

# A slot is checked through its header

`slot_of::<V>` cast the waker's data to `*mut Slot<V>` and read the slot's vocabulary and owner through it before checking that the slot was a `Slot<V>`. A place built on that pointer must be aligned for `Slot<V>`. A coroutine asking a request of another vocabulary, whose replies are aligned wider than the pump's (a reply with `#[repr(align(64))]` is enough), made that read undefined behaviour from safe code, where the spec promises the panic "polled by another vocabulary". Native builds tolerate the misaligned load; Miri reports it (night audit of 2026-12-03, finding 34).

The vocabulary and the owner move into a `Header`, the first field of every `Slot<V>`, whose layout does not depend on `V`. `slot_of` reads them through a `*const Header`, which any slot is aligned for, and casts to `Slot<V>` only once both checks passed.

The Miri runs gain `-Zmiri-symbolic-alignment-check`, so an access aligned by luck fails every run instead of some. tests/soundness.rs gains the regression and a guard where another thread reads the header while the driver's context writes the slot (finding 5): it is the only test catching a whole-slot reference taken in `slot_of`.

Consumers: none move. Valid code behaves the same; io-smtp and the IMAP port only rerun their suites.
