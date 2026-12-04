---
cairn: change
id: one-copy-per-vocabulary
status: landed
created: 2026-12-04
---

# One copy per vocabulary

Coroutines are generic over their vocabulary, so the crate picking a vocabulary compiles them for it, and a second vocabulary compiles them again. The night audit of 2026-12-03 (finding 13) measured it on a minimal SMTP sender (TCP, EHLO, AUTH PLAIN, one message, QUIT): over `Smtp` alone, 38935 LLVM IR lines and 895352 bytes stripped; over `Smtp` and an application vocabulary, 65880 lines and 969240 bytes; over `Smtp` and, for the application, `Smtp` inside a layer forwarding into the application's vocabulary, 42278 lines and 908416 bytes. A layer costs about an eighth of the IR and a sixth of the bytes of a second copy, but with one vocabulary only it costs more than running directly (41811 lines against 39077).

Nothing in the design says so: the crate docs invite every application to declare its own vocabulary, and nothing warns a binary that also drives the protocol's own vocabulary (through a blocking client built on it) that it compiles the protocol twice.

The design stays (owner's choice of generic coroutines). The crate docs and the vocabulary spec now state the cost and the rule: one vocabulary per protocol per binary, the protocol's own one inside a forwarding layer when the binary already drives it there.

`Io::write` also asked its chunks at two call sites with two closures, so each vocabulary compiled two `Ask` futures for one request; both sites now share one private ask, saving about 250 IR lines per vocabulary. `Io::write_owned`, landed meanwhile with its own ask, sends its single chunk through the same one, so each vocabulary compiles one `NetWrite` ask. No behaviour moves.

Consumers: none moves. io-smtp states the rule in its coroutine module.
