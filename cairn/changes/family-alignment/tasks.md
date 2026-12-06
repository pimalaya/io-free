---
cairn: tasks
change: family-alignment
---

# Tasks

## Rulings, in the proposal's order

- [ ] 3. Network profile: who stamps it on HTTP requests, and what a socket std client does with a non-zero one
- [ ] 3a. Gmail and Graph read deadline at 60 s; where the default read deadline lives
- [ ] 4. Socket vocabularies embedding `Net(group io_free::net_group)`
- [ ] 5. HTTP accessor, constructor and options names and types
- [ ] 6. One exported `http_send_error` walk in io-http; `send_error()`/`api()` on all API crates or none
- [ ] 7. Redirect paragraph in the JMAP, Gmail and Graph trait docs (and specs?)
- [ ] 8. One URL log helper in io-http, and its policy
- [ ] 9. `HttpClientStd::close_connections`, io-oauth wrapping `HttpClientStd`, default ALPN, `Debug` on the two HTTP std clients
- [ ] 10. Trait pairs under `client`, std clients under `std`
- [ ] 11. Method order, raw passthrough name, list number, credential type, borrowed arguments
- [ ] 12. io-smtp's small drifts, time through `TimeHost`
- [ ] 13. Scripted hosts aligned when next touched, or as a round

## After the rulings

- [ ] One task list per crate named by each ruling, written into that crate's cairn as its own change
- [ ] Shared rules folded into io-free's spec, or each crate's spec, through this change's delta

## Outside this change

- Review items 1 (lost connection) and 2 (deadlines): io-smtp and pimalaya-stream on the night of 2026-12-06; io-imap's std client refusing commands after a loss and Himalaya's `ImapHost` follow in their own repositories.
