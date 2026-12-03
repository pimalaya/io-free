---
cairn: log
change: owned-requests
landed: 2026-12-03
---

# Requests own their data

Review found two holes reachable from safe code, both rooted in requests borrowing the coroutine's data: a request polled once and abandoned or leaked within the same poll reached the host after its data was freed (reproduced natively, the host reading reallocated bytes, and under Miri), and the lifetime erased from a request came back shortened without proof of covariance, so an invariant user `Ask` let the host plant a dangling borrow. Drop guards would only close the first in part, a leak skipping them.

Requests now own their data: `Request::Ask` and `Vocab::Yield` lose their lifetime and are `'static`, writes carry a `Vec` of at most `WRITE_CHUNK` bytes (`Io::write` copying the pieces into chunks), endpoints and program commands own their strings. The driver erases no lifetime on requests any more; only replies, which the review found sound, still borrow the host's buffers. The slot also refuses a null data pointer, in case a linker folds the two identical waker vtables.

The cost is one copy of each byte written and one allocation per write request, as the pre-refactor model of io-smtp already paid, and a bounded memory for large messages. Hosts gain owned yields they may keep. io-smtp, its examples, send-backends and its fuzz targets moved; io-smtp's DATA now writes in chunks of `WRITE_CHUNK` instead of batches of 32 pieces.

The regression tests pass natively; the Miri run of the whole suite is pending.

Capabilities moved: driver (requests own their data, replies borrow).
