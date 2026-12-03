---
cairn: change
id: owned-requests
status: landed
created: 2026-12-03
---

# Owned requests

Two holes reachable from safe code remain in the driver, both found by review on 2026-12-03 and reproduced natively. A request borrowing the coroutine's data, polled once and abandoned within the same poll (a manual poll, a losing `select!` branch, a `Box::pin` then `mem::forget`), reaches the host after the borrowed data was freed. And the lifetime the driver erases from a request comes back shortened without proof of covariance, so a user `Request` with an invariant `Ask` lets the host plant a dangling borrow in it. Guards on `Drop` close the first only partly, since a leak skips them.

A request now owns its data. `Request::Ask` loses its lifetime and must be `'static`, so the slot holds an owned value and the driver hands it to the host without any lifetime to lie about. Writes carry their bytes in a `Vec`, `Io::write` copying the pieces into chunks of at most `WRITE_CHUNK` bytes, so writing a large message holds a bounded copy of it at a time. Endpoints and commands own their strings. Replies keep borrowing the host's buffers, which the review found sound.

The cost is one copy of each byte written, and one allocation per write request, as the pre-refactor model already did. Requests and yields lose their lifetimes, so a host may keep a request as long as it likes. Consumers move: io-smtp, its examples, send-backends and its fuzz targets.
