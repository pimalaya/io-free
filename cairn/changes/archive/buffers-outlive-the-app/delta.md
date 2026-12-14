---
cairn: change
id: buffers-outlive-the-app
part: delta
---

# Delta

## ADDED Requirements

### Requirement: A run may borrow read buffers kept out of the App

`App::with_buffers` SHALL return an `AppWithBuffers` over the `App`'s modules and read buffers the caller keeps, implementing `Run` for an `app!` catalogue and `RunAsync` for an `app_async!` one, so that a session whose streams outlive its `App` (an `App` borrowing a resource for one call) keeps the streams' unread bytes and out-of-step marks without moving them. A pump dropped on it SHALL mark the borrowed buffers, during an unwind as on an early return or a dropped future. The `App`'s own buffers SHALL be untouched by such a run. An application SHOULD hold one `App` for as long as its sessions, and build one per call over borrowed buffers only when a module borrows a resource for one call.

#### Scenario: A panic on borrowed buffers
- GIVEN a session keeping its read buffers, and an `App` built for one call
- WHEN a run over `app.with_buffers(&mut buffers)` panics mid-read
- THEN the session's buffers mark the stream out of step, the `App`'s own do not, and the next run on the session's is refused `OutOfStep` until the stream is closed

#### Scenario: A run dropped over borrowed buffers
- GIVEN an asynchronous catalogue and a session keeping its read buffers
- WHEN a run over them is dropped while its read waits
- THEN the session's buffers mark the stream out of step, and the next call's `App` over them is refused `OutOfStep`, unseen by its host

#### Scenario: Unread bytes cross Apps
- GIVEN a run over borrowed buffers reading one line of two the peer sent
- WHEN the next call's `App` runs over the same buffers
- THEN it reads the second line from them, asking the host nothing

## MODIFIED Requirements

### Requirement: An application declares its catalogue with app!

`app!` SHALL take one line per module, `field: path;`, each path naming a Rust module that exports `Module<'a>` and `Slot`, and SHALL generate `App<'a>` holding the modules (`App::modules`, an `AppModules`) and the read buffers, the vocabulary `AppVocab` with its sums `AppYield` and `AppOutput<'o>`, `App::new`, `App::with_buffers` with its `AppWithBuffers` (see "A run may borrow read buffers kept out of the App") and the implementation of `Run` for both. `app_async!` SHALL generate the same items from the same lines, implementing `RunAsync` instead: an application picks its runtime by the macro's name.

The other paragraphs and the scenarios stand.

## REMOVED Requirements
