---
cairn: delta
change: modules-by-concern
---

The added requirement goes to cairn/spec/requests.md, first; the modified one is in cairn/spec/vocabulary.md, which takes the gating rule the `vocab!` docs no longer carry.

## ADDED Requirements

### Requirement: Requests live in the module of their group

Each request SHALL live in the module of its group, the path naming its domain then its target: streams in `net` (read, write, close), with `net::connect`, `net::tls`, `net::wait` and `net::datagram`; files, directories and paths in `fs::file`, `fs::dir` and `fs::path`; `time`, `random` and `process` alone. Each group's `Io` methods SHALL live beside its requests, the `io` module keeping the token and `Io::r#yield`. No module SHALL re-export another's items.

#### Scenario: A wait imported
- GIVEN a coroutine asking a wait
- WHEN it imports the request
- THEN it names `io_free::net::wait::NetWait`, and `Io::wait` comes with the token

## MODIFIED Requirements

### Requirement: Groups and capabilities

An entry written `Name(group path)` SHALL embed a whole group of requests in one variant, so a host shared by every application can answer it. An entry MAY carry attributes, `#[cfg]` included: with every entry gated out, the vocabulary SHALL be empty, and so SHALL the host's match. `capability!` SHALL declare a trait whose bounds depend on a cfg, every type having it when the cfg is off.

#### Scenario: A network host shared by applications
- GIVEN a vocabulary embedding the network group
- WHEN a coroutine asks a network request
- THEN the host receives the group's own sum in one variant

## REMOVED Requirements
