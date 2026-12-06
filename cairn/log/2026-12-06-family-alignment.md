---
cairn: log
change: family-alignment
landed: 2026-12-06
status: landed
---

# One API shape across the io-free family

The owner ruled on every item of the cross-crate review of 2026-12-06 ("go pour l'alignement"), and every ruling is applied in the crates it names, each through a change of its own landed the same day. None binds io-free's own surface: the network group the socket vocabularies now embed (ruling 4) and the profile a connection names (ruling 3) are already io-free's requirements (vocabulary, "Groups and capabilities"; requests, "A connection names its network profile"), and the rest shapes the crates built on it. The delta stays empty and io-free's spec does not move; each rule lives where it binds, as follows (paths relative to ~/code/pimalaya, requirement names as in each spec).

- 3, the network profile. Socket crates carry it in their session options, and their std clients refuse a profile other than 0 before any socket opens: io-imap cairn/spec/std-client.md "Only the network profile the std client holds", io-smtp cairn/spec/client.md and io-managesieve cairn/spec/client.md, same name. On HTTP the host stamps it: io-http cairn/spec/layer.md "The host stamps the profile" (`HttpYield::set_profile`); io-oauth, io-jmap, io-gmail and io-msgraph say so in their trait docs (their family-alignment logs).
- 3a, deadlines. The default read deadline is pimalaya-stream's `NetHost::set_read_timeout`, stream cairn/spec/net.md "Read deadline". Every std client uses it: io-imap std-client.md "The std client bounds its reads", io-smtp client.md "The std client waits a minute at most", io-managesieve client.md "Read deadline", io-http std-client.md "The std client has a read deadline", io-oauth client.md, same name; Gmail and Graph read at 60 s (their logs). Every trait pair's `run` doc says the coroutines read with no deadline of their own (io-smtp and io-imap state it in their "One vocabulary over io-free's network group").
- 4, the socket vocabularies embed `Net(group io_free::net_group)`: io-imap cairn/spec/coroutines.md and io-smtp client.md "One vocabulary over io-free's network group", io-managesieve cairn/spec/coroutines.md "Vocabulary and bounds".
- 5, HTTP accessors and options: `http_auth() -> &SecretString`, secret constructors and `XClientStdOptions` in io-gmail and io-msgraph (their client specs and logs); io-jmap already had the accessor and the secret constructor, and keeps `JmapClientStdConnectOptions`, `JmapClientStd::connect` existing (its family-alignment proposal).
- 6, one walk for a failed exchange: io-http layer.md "A failure of the exchange is found in any error chain"; io-oauth client.md "A network failure is told from a refusal"; io-jmap, io-gmail and io-msgraph call the walk from `http_send_error` (their logs), `send_error()` and `api()` gone from the client errors.
- 7, a host never follows a redirect: io-http layer.md "A redirect is never followed"; io-oauth, io-jmap, io-gmail and io-msgraph cairn/spec/client.md "A host never follows a redirect".
- 7b, `HttpRedirectDecide` and `HttpRedirectDecision`: io-http layer.md "A redirect is followed only as the host decides"; io-jmap's `jmap_session_get` asks it (io-jmap cairn/spec/responses.md, session discovery and redirects).
- 8, one URL log policy: io-http cairn/spec/messages.md "A URL is shown redacted for a log line" and "An invalid base URL is shown redacted"; `JmapUrlLog`, `GmailUrlLog` and `MsgraphUrlLog` gone; io-oauth's redirect errors print through `HttpUrlLog` (its redirect-url-redaction change).
- 9, the HTTP std clients: io-http std-client.md "The std client closes its connections on demand" and "The std client shows no credential"; io-oauth client.md "The std client's Debug hides its secrets", `Oauth20ClientStd` wrapping `HttpClientStd`; `http/1.1` offered by default in io-jmap, io-gmail and io-msgraph client.md "The std client offers HTTP/1.1".
- 10, the trait pairs under `client`, the std clients under `std`: io-smtp client.md "Features", io-managesieve cairn/spec/packaging.md "Feature layers", io-imap coroutines.md ("The bare core is no_std"), and the client and packaging specs of io-http, io-oauth, io-jmap, io-gmail and io-msgraph.
- 11, naming: Target_Verb trait methods in io-managesieve and io-oauth, `raw` for every passthrough (io-jmap, io-msgraph; io-gmail client.md "The passthrough sends a request as it is"), singular list targets in io-gmail and io-msgraph, one `authenticate(Sasl, opts)` in the socket crates (io-imap coroutines.md "One AUTHENTICATE over every framed mechanism", io-smtp cairn/spec/auth.md "One coroutine per framed mechanism"), borrowed arguments (io-smtp client.md "The commands borrow their arguments", io-managesieve), io-msgraph client.md "The operations return their headers".
- 12, io-smtp's small drifts: io-smtp's family-alignment change (thiserror, `Greeting`, the two trait doc paragraphs, `io-free` optional). io-imap's watch keeps its own sleep, moving it onto `TimeHost` changing its shutdown and interval (io-imap's log of 2026-12-06 leaves that to the owner).
- 13, scripted hosts: the testing specs of io-imap, io-smtp and io-managesieve, "The scripted host"; the HTTP crates' test hosts in their logs (io-http's src/script.rs stays crate-private).
- 14, an error shows its cause in its message or as its source, never both: the family guideline crate-009 (.github/GUIDELINES.md), and io-smtp cairn/spec/errors.md "An error names its cause once"; io-free's own errors already print their own level only (its hand-written-errors log).

Applications host the crates: Himalaya's hosts follow the rulings in its active change one-io-free-host.

Capabilities moved: none in io-free.
