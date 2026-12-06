---
cairn: log
change: zero-read-timeout
landed: 2026-12-05
---

# A zero read timeout reads only what is there

A network read asking `Duration::ZERO` takes only the bytes, or the end of the stream, already there, and the host answers `TimedOut` at once otherwise, arming no timer. Documented on `NetRead` and `Io::read_timeout`; io-free's code is unchanged, the host keeps the contract. Asked by io-http's review of 2026-12-05: its layer's reuse probe paid a timer tick per reuse. pimalaya-stream's `NetHost` reads without blocking on a zero timeout (its change zero-timeout-read), and io-http's probe asks it.

Capabilities moved: requests (added "A zero read timeout reads only what is there").

Verified: `cargo test --all-features`, clippy on all targets and features, rustdoc with warnings denied. No change to src/driver.rs, so no Miri run.
