---
cairn: log
change: one-copy-per-vocabulary
landed: 2026-12-04
---

# One copy per vocabulary

Each vocabulary a coroutine runs over compiles a copy of it in the crate picking the vocabulary. On a minimal SMTP sender, a second vocabulary took the binary from 38935 to 65880 LLVM IR lines and from 895352 to 969240 bytes stripped, while running the session over `Smtp` inside a layer forwarding into the second vocabulary took it to 42278 lines and 908416 bytes. The crate docs and the vocabulary spec now say so and give the rule: one vocabulary per protocol per binary, the protocol's own inside a forwarding layer when the binary already drives it there. With one vocabulary only, running directly stays cheaper than a layer.

`Io::write` asks every chunk through one private `write_chunk`, so a vocabulary compiles one `Ask` future for writes instead of two: 247 IR lines, 5 functions and about 600 bytes less per vocabulary on the same sender (38688 lines and 894760 bytes over `Smtp`, measured before `Io::write_owned` landed). `Io::write_owned` sends its single chunk through `write_chunk` as well, so it adds no third one. No behaviour moved.

io-smtp states the rule in its coroutine module. Left open: a CI guard on an IR or size budget.

Capabilities moved: vocabulary (one copy per vocabulary).
