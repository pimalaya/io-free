---
cairn: tasks
change: family-alignment
---

# Tasks

## Rulings, in the proposal's order (all ruled 2026-12-06)

- [x] 3. Network profile: who stamps it on HTTP requests, and what a socket std client does with a non-zero one
- [x] 3a. Gmail and Graph read deadline at 60 s; where the default read deadline lives
- [x] 4. Socket vocabularies embedding `Net(group io_free::net_group)`
- [x] 5. HTTP accessor, constructor and options names and types
- [x] 6. One exported `http_send_error` walk in io-http; `send_error()`/`api()` on all API crates or none
- [x] 7. Redirect paragraph in the HTTP trait docs and a requirement in each spec
- [x] 7b. `HttpRedirectDecide` and `HttpRedirectDecision { Stop, FollowWithoutAuth, FollowWithAuth }`
- [x] 8. One URL log helper in io-http, and its policy
- [x] 9. `HttpClientStd::close_connections`, io-oauth wrapping `HttpClientStd`, default ALPN, `Debug` on the two HTTP std clients
- [x] 10. Trait pairs under `client`, std clients under `std`
- [x] 11. Method order, raw passthrough name, list number, credential type, borrowed arguments
- [x] 12. io-smtp's small drifts, time through `TimeHost`
- [x] 13. Scripted hosts aligned when next touched, or as a round

## After the rulings

- [x] One task list per crate named by each ruling, written into that crate's cairn as its own change: family-alignment in io-imap, io-smtp, io-managesieve, io-http, io-oauth, io-jmap, io-gmail and io-msgraph, all landed on 2026-12-06; pimalaya-stream's `NetHost::set_read_timeout` (its connect-and-write-deadlines, archived); Himalaya's hosts in its one-io-free-host change
- [x] Shared rules folded into io-free's spec, or each crate's spec, through this change's delta: none is io-free's to state, so the delta stays empty and every rule lives in the spec of the crate it binds (the log of 2026-12-06 maps them)

## Outside this change

- Review items 1 (lost connection) and 2 (deadlines): io-smtp and pimalaya-stream on the night of 2026-12-06; io-imap's std client refusing commands after a loss and Himalaya's `ImapHost` follow in their own repositories.
