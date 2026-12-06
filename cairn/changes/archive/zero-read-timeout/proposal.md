---
cairn: change
id: zero-read-timeout
status: landed
created: 2026-12-05
---

# A zero read timeout reads only what is there

## Why

io-http's layer checks an idle connection before reusing it with a read asking a timeout: nothing found means alive, a byte or the end of the stream means closed. io-free said nothing about a zero timeout, so the layer asked 1 ms, and pimalaya-stream's `NetHost` raised a zero one to a socket timeout of 1 µs, which the kernel rounds up to a timer tick: every reuse paid a tick (io-http review of 2026-12-05).

## What

- A zero timeout (`Duration::ZERO`) on `NetRead` reads only what is already there: the host takes the bytes, or the end of the stream, that came without waiting for any, and answers `NetError::TimedOut` at once otherwise.
- Documented on `NetRead` and `Io::read_timeout`. No code changes in io-free: the host keeps the contract.

Consumers moved: pimalaya-stream's `NetHost` reads without blocking on a zero timeout; io-http's layer probes with it. Other hosts (applications, examples) asking or answering timeouts should honour it; a host that cannot time out a read at all is unaffected, never asked one by io-http when its probe is off.
