---
cairn: tasks
change: owned-requests
---

# Tasks

- [x] `Request::Ask` and `Vocab::Yield` without lifetime, `'static`; `vocab!` and `net_group!` follow
- [x] Owned `NetWrite`, `NetEndpoint`, `ProcessCommand`; `Io::write` chunked by `WRITE_CHUNK`
- [x] Driver: no lifetime erased on requests; null data refused in `slot_of`
- [x] Regression tests of the first hole (abandoned request, leaked request) in tests/soundness.rs, passing natively; the second cannot be written any more (`Ask` has no lifetime)
- [ ] Miri on the whole suite, with the evening run
- [x] io-smtp, its examples, send-backends and fuzz targets on the new API, `smtp_data` writing in chunks
- [x] Fold into spec/driver.md, log, archive
