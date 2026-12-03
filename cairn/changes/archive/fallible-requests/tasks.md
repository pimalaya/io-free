---
cairn: tasks
change: fallible-requests
---

# Tasks

- [x] `NetError` with `Failed(Arc<dyn Error + Send + Sync>)`, its source the host's error itself
- [x] Network replies as `Result`s; `NetRead` asks a handle and an optional timeout
- [x] `Io::read`, `Io::read_timeout`, `Io::read_until`, fallible `write`, `connect`, `tls_upgrade`, `close`
- [x] `NetFallible`, `Answer::fail` and `Pump::fail`
- [x] `time` module: `TimeNow`, `TimeSleep`, `TimeInterrupted`, `TimeIo`, `Io::now`, `Io::sleep`
- [x] Infallible `Forward::pass` and `forward`; `BufferFull` answered to the inner read; forwarded `NetClose` forgets the layer's buffer
- [x] `ReadView::consume` saturating
- [x] Tests over every line, clippy and docs clean (tarpaulin llvm reports seven lines of `Pump::step`, an artifact the previous commit shows too)
- [ ] Miri on the whole suite, with the evening run
- [x] io-smtp, its examples, send-backends and fuzz targets on the new API, with failure tests
- [x] Fold into spec, log, archive; CHANGELOG
