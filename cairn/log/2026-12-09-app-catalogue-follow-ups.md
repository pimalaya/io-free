---
cairn: log
change: app-catalogue-follow-ups
landed: 2026-12-09
---

# App catalogue follow-ups

Owner-requested fixes after the app catalogue (cairn/changes/the-app-catalogue, journal "Follow-ups noted"), under the owner's principle that the catalogue is internal machinery: no user-visible behaviour changes.

Owned views. `App::new<'c, C>(config: &'c C)` borrows the configuration for its own `'c`, decoupled from the modules' `'a`: `FromConfig<'c, C>` gains an impl for `Arc<T>`, cloned from `C: AsRef<Arc<T>>`, and the `&'a T` impl asks `'c: 'a`. A catalogue whose modules own their views (`()`, `Arc<View>`) builds an `App<'static>` from a configuration living less, so an application keeping an `App` beside a long-lived session leaks nothing. Borrowed views keep working, and `AppModules` keeps its `PhantomData<&'a ()>` (E0392). A blanket `FromConfig<'c, Arc<T>> for Arc<T>`, letting a bare `Arc` be the configuration, conflicts with the `AsRef` impl (E0119, upstream may implement `AsRef<Arc<T>>` for `Arc<T>`): a configuration that is one shared view is a newtype of the application's.

`EnvGet` answers `Result<Option<String>, EnvGetError>`: `Ok(None)` when unset, `Err(EnvGetError::NotUnicode)` when the value is not valid Unicode, so io-free-hosts' system proxy fails naming the variable again, as it did before the catalogue. A coroutine wanting the former reading takes `.ok().flatten()`.

`NotifySendParams` gains `sound_name: Option<String>`, a freedesktop sound name, and `Io::notify_send` takes the params whole (`notify_send(params)` instead of `notify_send(summary, body)`), so carillon's `AUDIO` alarm asks `alarm-clock-elapsed` again.

`fs::path::FsPath`, a path as the host's platform spells it (`OsStr::as_encoded_bytes`: bytes on Unix, WTF-8 on Windows), shown lossily, converting from `String`, `&String` and `&str` as is. `FsFileRead` and `FsPathMeta` take one (`Io::file_read` and `Io::path_meta` take `impl Into<FsPath>`, so callers passing text compile as before), the two requests pimalaya-config's loader asks with a path given on the command line: a `-c` path that is not UTF-8 was read lossily since the catalogue. The other requests keep text paths, as the fs module's "Paths" rule says, to spare io-maildir, io-vdir and io-mbox a migration their paths, built from text, do not need; extending `FsPath` to them is a follow-up if a user path ever reaches them.

Tests: 169 before, 174 passed and 8 ignored after with all features. New: an `App<'static>` outliving its configuration and a shared view beside a borrowed one (tests/app.rs), a notification carrying its sound, the `EnvGetError` message, a path that is not UTF-8 reaching the host byte for byte (tests/fs.rs). Miri: 174 passed in both aliasing models (`-Zmiri-symbolic-alignment-check`, then with `-Zmiri-tree-borrows`).

Consumers moved: every module serving `EnvGet`, `NotifySend`, `FsFileRead` or `FsPathMeta` (io-free-hosts, scripted hosts in io-maildir, io-vdir and io-mbox tests, applications' test modules), every caller of `Io::notify_send` (pimalaya-config) and every reader of `Io::env_get`'s reply (io-free-hosts, pimalaya-config).

Capabilities moved: vocabulary (the configuration is the only argument), requests (environment, notifications, filesystem paths).
