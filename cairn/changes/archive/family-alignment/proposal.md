---
cairn: change
id: family-alignment
status: landed
created: 2026-12-06
---

# One API shape across the io-free family

## Why

The night of 2026-12-05 to 2026-12-06 ported io-imap, io-smtp, io-managesieve, io-http, io-oauth, io-jmap, io-gmail and io-msgraph onto io-free, and Himalaya became a host for all of them (its src/imap/host.rs, src/sieve/host.rs, src/http.rs and src/pim.rs). A read-only cross-crate review of 2026-12-06 found the ports consistent where io-imap's template reached (the `XClient`/`XClientAsync` pair with `run`, `Send`-only async twins, `XClientError` with `Transport`, the socket crates' connect shape, crate-prefixed Target_Verb coroutines, git pins on `coroutine-v2`), and drifting elsewhere. Each drift costs an application implementing several trait pairs on its own host: one more rule to learn per crate, or one more copy of the same glue.

This change gathers the drifts for the owner to rule on, ranked as the review ranked them: what an application host pays first. Each item says what exists (paths are relative to ~/code/pimalaya), the alignment the review suggests, and the question a ruling needs. Once ruled, an item becomes tasks in the crates it names, and the rules shared by every crate fold into io-free's spec or into each crate's. The owner ruled on 2026-12-06 (section "Owner rulings, 2026-12-06").

## Being fixed on the night of 2026-12-06 (not part of this change)

- Review item 1, a lost connection on a tagless or out-of-step stream: io-smtp gains io-managesieve's shape (`is_connection_lost`, `ConnectionLost`, the std client refusing commands after a loss, the trait doc paragraph). io-imap's own gap (its std client does not refuse later commands, its trait docs say nothing) and Himalaya's `ImapHost` follow from the same ruling and stay with their crates.
- Review item 2, deadlines: io-smtp gets a `read_timeout` (60 s) and its `NetHost` connect and write timeouts, and pimalaya-stream works on its side of the deadline policy. Gmail and Graph keeping 30 s against the family's 60 s, and one sentence on the deadline in every trait pair's `run` doc, are not settled by that work: see item 3a below.

## Items for the owner

### Cost per host (review items 3 and 4)

**3. The network profile reaches requests three different ways.**

- Socket crates: a `profile: NetProfile` field in the session options, worded identically (io-imap src/session.rs:302-304, io-smtp src/session.rs:380-383, io-managesieve src/session.rs:289-292). Their std clients build `NetHost::new(tls, proxy)`, which holds profile 0 only, so a non-zero profile from a shared config fails at connect, with no doc saying so.
- io-oauth: the caller builds `HttpSendParams`, with an overridable `post()` on the trait (src/client.rs:168, 260).
- io-jmap, io-gmail, io-msgraph: every coroutine asks `HttpSendParams::new`, profile 0 (io-jmap src/rfc8620/send.rs:123, io-gmail src/v1/send.rs:415, io-msgraph src/v1/send.rs:551). io-jmap cairn/spec/coroutines.md:12 says a host serving several backends sets the profile of the backend whose coroutine it runs; the Gmail and Graph specs and all three trait docs are silent. io-http offers no helper to rewrite the profile of a `HttpYield`, and `HttpClientStd::send_http10` hard-codes profile 0 (io-http src/client.rs:267).
- Suggested: rule once for HTTP that the host sets the profile; add an io-http helper (e.g. `HttpYield::with_profile(NetProfile)` covering `Send` and `StreamOpen`) and the same paragraph in the docs of the `HttpClient`, `Oauth20Client`, `JmapClient`, `GmailClient` and `MsgraphClient` pairs; document in the socket crates' std connect that only profile 0 exists, or have it ignore `session.profile`.
- Question: is the profile the host's to stamp (HTTP) while the socket crates carry it in their options, or should both carry it the same way? And should a socket std client refuse a non-zero profile, or ignore it?

**3a. Deadline remainders after item 2.** `GMAIL_READ_TIMEOUT` (io-gmail src/v1/client.rs:104) and `MSGRAPH_READ_TIMEOUT` (io-msgraph src/v1/client.rs:200) are 30 s, kept because master's stream waited 30 s, against 60 s in io-imap, io-managesieve, io-http and io-oauth; Himalaya overrides all three HTTP backends to 60 s (src/http.rs:33-35). The `timeout.or(read_timeout)` plus `set_connect_timeout`/`set_write_timeout` glue is copied in io-imap src/client.rs:1232 and 1296, io-managesieve src/client.rs:627, io-http src/client.rs:346-365, io-oauth src/client.rs:677-698 and Himalaya (imap/host.rs:133, sieve/host.rs:132, http.rs:163, pim.rs:350); no trait doc tells an implementor of `run` that the coroutines read with `None`.

- Suggested: Gmail and Graph at 60 s; a `NetHost::set_read_timeout` (a default for reads asking none) so std clients and hosts forward reads with `host.answer`; one sentence on the deadline in every trait pair's `run` doc.
- Question: 60 s for Gmail and Graph (a behaviour change for their std clients)? And does the default read deadline belong to `NetHost`, if the night's pimalaya-stream work did not already settle it?

**4. The socket vocabularies do not embed io-free's net group.**

- `Imap`, `Smtp` and `Managesieve` list `Read`, `Write`, `Connect` and `TlsUpgrade` one by one (io-imap src/coroutine.rs:75-83, io-smtp src/coroutine.rs:102-109, io-managesieve src/coroutine.rs:40-47), though io-free offers `Net(group io_free::net_group)` (cairn/spec/vocabulary.md:27), which pimalaya-stream's `NetHost::answer` answers in one line, and Himalaya's pim vocabulary already uses it (src/pim.rs:361).
- The same 25-line match appears in `ImapClientStd`, `SmtpClientStd`, `ManagesieveClientStd`, Himalaya's `ImapHost` (imap/host.rs:111-147) and `SieveHost` (sieve/host.rs:116-148). No cairn gives a reason for the split.
- Suggested: `Imap { Net(group io_free::net_group), Tag(ImapTagNext) }`, `Smtp { Net(group ..) }`, `Managesieve { Net(group ..) }`; the pumps become `host.answer(ask, answer)` plus the tag arm.
- Question: embed the whole net group (a socket vocabulary then also names `NetWait`, `NetClose` and the rest), or keep four explicit entries and document why?

### API dialects, best settled before any release (review items 5 to 8)

**5. HTTP trait accessors and constructors.**

- Credential accessor: io-gmail `auth() -> &HttpAuthBearer` (src/v1/client.rs:227), io-msgraph `http_auth() -> &HttpAuthBearer` (src/v1/client.rs:316), io-jmap `http_auth() -> &SecretString` (src/client.rs:356, the whole header value, Basic or Bearer). Std fields: `GmailClientStd.auth`, `MsgraphClientStd.auth`, `JmapClientStd.http_auth`.
- Constructors: `GmailClientStd::new(token: impl ToString, opts)` (src/v1/client.rs:840) and `MsgraphClientStd::new(token: impl ToString, opts)` (src/v1/client.rs:1079) take the token as plain text, `JmapClientStd::new(http_auth: SecretString, opts)` (src/client.rs:961) a secret.
- Options: `GmailClientStdConnectOptions` and `MsgraphClientStdConnectOptions` are named after a `connect` their clients lack; io-http (`HttpClientStd::new(NetHost)`, src/client.rs:233) and io-oauth (`Oauth20ClientStd::new(NetHost, token_endpoint, client_id)`, src/client.rs:520) take a ready `NetHost` and a pub `read_timeout` field. Himalaya bridges with one context struct per crate (src/gmail/client.rs:47-72 and its siblings).
- Suggested: `http_auth` everywhere (Gmail renames `auth` and its field); constructors take `HttpAuthBearer` or `SecretString`, never `impl ToString`; one options shape `{ tls, proxy, read_timeout }` (plus `user_id` where needed), also for io-http and io-oauth, or all named `XClientStdOptions`.
- Question: which accessor type, `HttpAuthBearer` or the whole header as `SecretString`? And the options name: `XClientStdConnectOptions` for all, or `XClientStdOptions` for the HTTP crates that have no `connect`?

**6. Error helpers for "network failure, retry later".**

- Socket crates: `is_connection_lost` in io-imap and io-managesieve (io-smtp gets it tonight, item 1).
- io-jmap, io-gmail, io-msgraph: `http_send_error()`, three near-identical source-chain walks (io-jmap src/client.rs:272-294, io-gmail src/v1/client.rs:156-176, io-msgraph src/v1/client.rs:244-266, plus `MsgraphSendError::http_send_error`). Gmail alone adds `send_error()` and `api()`; Graph has `send_error()` but no `api()`.
- io-oauth's `Oauth20ClientError` and io-http's `HttpClientError` have no helper, so a token refresh cannot tell a network failure from a refusal without downcasting; io-http has only `HttpSendError::is_refused` (src/coroutine.rs:171).
- Suggested: io-http exports one public chain walk, e.g. `io_http::coroutine::http_send_error(&(dyn Error + 'static)) -> Option<&HttpSendError>` filtering `is_refused`; each HTTP client error (io-oauth's and io-http's included) gets a one-line `http_send_error`.
- Question: one exported walk in io-http, and `send_error()`/`api()` on every API crate or on none?

**7. Redirect warnings for implementors.**

- Only io-oauth's trait docs tell a host never to follow a 3xx, lest secrets reach another origin (src/client.rs:211-216, 276-279); io-http's says only that a 3xx comes back (src/client.rs:110). `JmapClient`, `GmailClient` and `MsgraphClient` send a bearer or Basic `Authorization` on every request, and their trait docs never mention redirects. io-jmap's `jmap_session_get` follows same-origin redirects itself, five at most (src/client.rs:376-379), which is fine but unstated next to the rule.
- Suggested: copy io-oauth's paragraph into the JMAP, Gmail and Graph trait docs, io-jmap's adding its same-origin exception.
- Question: docs only, or also a requirement in each crate's spec?

**7b. A host may decide a redirect, the coroutine deciding by default.** Raised by the owner on 2026-12-06. A redirect is part of some protocols: `jmap_session_get` (io-jmap), `http_well_known` (io-http) and the OAuth discoveries. `https://fastmail.com/.well-known/jmap` answers 302 to `https://www.fastmail.com/.well-known/jmap`, another origin, so `jmap_session_get` fails today with `UnexpectedRedirect` on a legitimate discovery. Whether to follow there, and whether the credential goes along, is a decision an application may want (a GUI asking the user, a CLI reading a list of trusted origins).

- io-http adds a request `HttpRedirectDecide`, its params `{ status, method, from, to, same_origin, proposed }`, its output an `HttpRedirectDecision { Stop, FollowWithoutAuth, FollowWithAuth }`. The coroutine puts its own policy in `proposed`; `HttpLayer::answer` replies `proposed`, so a host delegating to the layer sees nothing, and a host matching the request before the layer decides (a middleware).
- The host decides, the coroutine executes: it alone builds the next request, sends `Authorization` only on `FollowWithAuth`, and keeps its own bounds (five hops in io-jmap) whatever the host answers.
- Only GET and HEAD ask: a 307 or 308 on any other method fails without asking, so a non-idempotent call is never replayed.
- Only where a redirect belongs to the protocol (the session, the well-known URIs, the OAuth discoveries); an API call's 3xx stays an `UnexpectedRedirect`.

**8. URL redaction: one job, four helpers.**

- io-http's `UrlDebug` (src/rfc9110/request.rs:115) is `pub(crate)` and Debug-only: userinfo marked `[REDACTED]@`, query keys kept with redacted values. `JmapUrlLog` (io-jmap src/rfc8620.rs:75) and `MsgraphUrlLog` (io-msgraph src/v1/send.rs:87) are byte-identical: on `&str`, Display and Debug, the whole query dropped, userinfo dropped silently. `GmailUrlLog` (io-gmail src/v1/send.rs:90) is on `&Url`, Display only, with a `pub` field.
- io-oauth redacts nothing: every `Redirect { url: Url, code }` error prints the full target in Display and derived Debug (`#[error("Unexpected redirection {code} to {url}")]` at src/rfc6749/refresh_access_token.rs:70, src/rfc8628/auth.rs:87, src/rfc8628/token.rs:78, src/rfc7009/revoke.rs:73, src/rfc7591/register.rs:198, src/rfc6749/client_credentials.rs:113, src/rfc7523/auth_grant.rs:132, src/rfc7523/client_auth.rs:85). No cairn justifies the copies.
- Suggested: io-http exports one `HttpUrlLog<'a>(&'a str)` with Display and Debug and one policy (io-http's, more informative and as safe); io-jmap, io-gmail, io-msgraph and io-oauth use it, io-oauth's redirect errors printing through it.
- Question: which policy, io-http's (keys kept, values redacted) or the API crates' (query dropped whole)?

### When next touched (review items 9 to 13)

**9. Std client internals that diverge with no reason in any cairn.**

- io-oauth re-implements `HttpClientStd` (its own `READ_BUFFER_SIZE`/`LIMIT`, `NET`, pump and `net()`, src/client.rs:93-101, 650-698), where io-jmap, io-gmail and io-msgraph wrap `HttpClientStd` and expose `http()`; the likely cause is that `HttpClientStd` cannot close its idle connections, which device polling needs (src/client.rs:631-644). Himalaya's src/http.rs:153-176 is a third copy of `net()`.
- Default ALPN: `HttpClientStd::default()` and `Oauth20ClientStd` offer `http/1.1` (`HttpLayer::default`, io-http src/layer.rs:131); `JmapClientStd`, `GmailClientStd` and `MsgraphClientStd` copy `tls.rustls.alpn` into the layer, empty by default, so they offer none, as Himalaya's `HttpHost` does.
- `HttpClientStd` (io-http src/client.rs:193) and `Oauth20ClientStd` (io-oauth src/client.rs:463) have no `Debug`, where the six other std clients implement a redacting one. `default_alpn()`/`default_port()` exist on the socket std clients, only `default_alpn()` on the HTTP ones, nothing on io-oauth.
- Suggested: `HttpClientStd::close_connections` and `Oauth20ClientStd` wrapping `HttpClientStd`; export `net()` from io-http (or let item 3a remove it); one default ALPN; a redacting `Debug` on both.
- Question: offer `http/1.1` by default everywhere, or nothing?

**10. The feature gate of the trait pairs contradicts their docs.**

- All eight put the trait pair, `XClientError`, `IO` and `HANDLE` in a `client` module gated on `std` (io-imap src/lib.rs:166-168, io-smtp src/lib.rs:112, io-managesieve src/lib.rs:113, io-http src/lib.rs:76, io-oauth src/lib.rs:184, io-jmap src/lib.rs:150, io-gmail src/v1/mod.rs:11, io-msgraph src/v1/mod.rs:10). `std` pulls pimalaya-stream's `net` (and `rand` in the socket crates), while every trait doc names a JNI upcall bridge or a platform HTTP stack as the implementor, and the owner ruled that applications are hosts using no std client: the Android app would compile `NetHost` for nothing. The same gap is an open task in io-jmap, io-oauth and io-managesieve.
- Suggested: the traits, the error (minus io-imap's `Io(io::Error)`), `IO` and `HANDLE` under `client`; `XClientStd`, its options and `connect` under `std`.
- Question: move the traits under `client` in every crate at once?

**11. Naming of trait methods and arguments.**

- Order: Target_Verb in io-jmap (`email_get`), io-gmail (`label_get`, `messages_list`) and io-msgraph; Verb_Target in io-managesieve (`list_scripts`, `get_script`, `put_script`, `activate_script`, src/client.rs:433-466) and io-oauth (`request_access_token`, `refresh_access_token`, `revoke_token`, `register_client`), whose coroutines are Target_Verb (`managesieve_script_list`, `oauth20_access_token_request`); protocol verbs in io-imap and io-smtp (`select`, `ehlo`), which is fine.
- Raw passthrough: `raw` (IMAP, SMTP, Sieve), `send_raw` (JMAP), `send` (Graph, the name of io-http's `HttpClient::send` with another meaning), none in Gmail.
- Lists: singular in `imap_mailbox_list` and `managesieve_script_list`, plural in `gmail_messages_list` and `msgraph_messages_list`, Gmail mixing in `gmail_send_as_list`.
- Credentials: io-imap's auth methods take `password: &str` and `token: &str` (src/client.rs:733-788), io-smtp's `&SecretString`, io-managesieve a single `authenticate(Sasl, opts)`.
- Ownership: io-managesieve's trait methods take owned `String`/`Vec<u8>` (`get_script(name: String)`, `put_script(name: String, script: Vec<u8>)`), where io-imap and io-smtp borrow (io-smtp's spec requires it, cairn/spec/client.md "The commands borrow their arguments").
- io-msgraph's trait wraps every output in `MsgraphSendOutput<T>` (response plus headers, src/v1/send.rs:377), Gmail returns `T`: probably justified (Retry-After), but unstated.
- Suggested: Target_Verb trait methods everywhere but protocol verbs; one name for the raw passthrough; one number for lists; `&SecretString` credentials (or `authenticate(Sasl, opts)` in all three socket crates); borrowed arguments; a sentence in io-msgraph's spec on `MsgraphSendOutput`.
- Questions: plural or singular lists, family-wide? `raw` or `send_raw`? `&SecretString` methods or one `authenticate(Sasl, opts)`?

**12. Smaller drifts.**

- `SmtpClientError` has hand-written `Display`/`Error` without thiserror (io-smtp src/client.rs:69-170), and its variant `SmtpGreeting` repeats the crate prefix where io-imap and io-managesieve say `Greeting`.
- The SMTP trait docs lack the paragraphs on `run` taking any future and panicking at its first resume, and on not being dyn-compatible, which the other seven carry.
- io-smtp's `io-free` dependency is not optional under `client`, the others' is.
- `Gmail`/`Msgraph` place `client` and `send` under `v1::`, io-jmap under the crate root and `rfc8620::send` (justified by versioned APIs).
- io-imap's mailbox watch answers time itself (`watch_sleep`, src/client.rs:1585-1600) though pimalaya-stream's `TimeHost::interruptible` reproduces it; io-oauth's device polling calls `thread::sleep`.
- Suggested: align io-smtp on the others (thiserror, `Greeting`, the two doc paragraphs, `io-free` optional); io-imap's watch and io-oauth's polling on `TimeHost`.
- Question: none beyond consent; these follow the family rules already written.

**13. Scripted test hosts (tests only, no cost to applications).**

- The socket crates' src/coroutine/script.rs with `Step` (`Write`, `Read`, `Connect`, `ConnectWith`, `TlsUpgrade`, `Fail`): io-imap and io-smtp add `ReadForever`, io-managesieve lacks it but adds `Scripted`; io-imap and io-managesieve have `script` plus `run`, io-smtp only `script`.
- The HTTP crates' src/script.rs: io-http's `script` returns a Net-level `Run` (`AnyWrite`, `TimedOut`); io-jmap and io-gmail return `Run` with `requests()`/`wire()` and `send_with(status, headers)`; io-msgraph `Run` with `sends()` and a three-argument `send_with(status, headers, body)`; io-oauth a `(output, Vec<HttpSendParams>)` tuple. Himalaya keeps a fourth, Net-level script (src/http_script.rs).
- Suggested: align `script`/`run`/`Run` and the helper names when each crate is next touched.
- Question: none; a ruling is needed only if the owner wants it done as its own round.

## Owner rulings, 2026-12-06

The owner accepted the controller's recommendation on every item ("go pour l'alignement"), named the decision type of 7b `HttpRedirectDecision` with `FollowWithAuth` and `FollowWithoutAuth`, and kept the round for before any release:

3. The profile stays where each protocol carries it: in the session options of the socket crates (one session, one profile), stamped by the host on HTTP (one `HttpSend` exchange shared by several backends). io-http adds a helper setting the profile of an `HttpYield` (its `Send` and `StreamOpen`), and every HTTP trait pair's docs say the host stamps it. A socket std client refuses a non-zero profile at connect, with an error naming it, instead of failing on an unknown profile.
3a. Gmail and Graph read at 60 s like the family. The default read deadline lives in `NetHost::set_read_timeout` (pimalaya-stream, 2026-12-06); every std client and host uses it, and every trait pair's `run` doc says the coroutines read with no deadline of their own.
4. `Imap`, `Smtp` and `Managesieve` embed `Net(group io_free::net_group)`; their pumps answer it with `NetHost::answer`.
5. `http_auth() -> &SecretString` (the whole header value) in every HTTP API trait, `GmailClientStd` and `MsgraphClientStd` renaming `auth`; constructors take a secret, never `impl ToString`; `XClientStdOptions` for the HTTP crates, which have no `connect` (the socket crates keep `XClientStdConnectOptions`).
6. io-http exports one walk returning the `HttpSendError` of an exchange that failed (refusals filtered out); every HTTP client error, io-oauth's and io-http's included, gets a one-line `http_send_error`. `send_error()` and `api()` go unless a consumer uses them.
7. The redirect paragraph in the trait docs of io-http, io-jmap, io-gmail and io-msgraph (io-oauth's adapted), and a requirement in each crate's spec: a host hands a 3xx back unchanged and never follows it itself; it answers `HttpRedirectDecide` to decide one.
7b. As written above.
8. io-http's policy (keys kept, values redacted, userinfo marked) through its public `HttpUrlLog`; `JmapUrlLog`, `GmailUrlLog` and `MsgraphUrlLog` go.
9. `http/1.1` offered by default everywhere; `HttpClientStd::close_connections`; `Oauth20ClientStd` wraps `HttpClientStd`; a redacting `Debug` on both.
10. In every crate at once: the trait pair, `XClientError` (but io-imap's `Io` variant), `IO` and `HANDLE` under `client`; `XClientStd`, its options and `connect` under `std`.
11. Trait methods Target_Verb but protocol verbs; `raw` for every passthrough; singular targets in list names (`gmail_message_list`); one `authenticate(Sasl, opts)` in the three socket crates; borrowed arguments; a sentence in io-msgraph's spec on `MsgraphSendOutput`.
12. Done in this round.
13. Done in this round, each crate's scripted host taking the shape of io-imap's (`script`, `run`, `Run`) and io-jmap's (`requests()`, `wire()`, `send_with`).
14. Added by the owner later on 2026-12-06: an error shows its cause in its message or declares it as its source, never both (a `#[error("...: {0}")]` with `#[source]` or `#[from]` on the same field prints the cause twice in a chained report, as Himalaya's `account check` showed). Applied family-wide by the coherence pass before the merge to master.

## Already consistent (no action)

The `XClient`/`XClientAsync` pair with `run<F, T, E>(&mut self, F) -> Result<T, XClientError> where XClientError: From<E>` in every crate; `Send`-only async twins; one `x_client_commands!`/`x_client_methods!` macro per crate but io-http (two hand-written methods, justified); `pub const IO`, and `HANDLE` with a defaulted `handle()` in the socket crates; `XClientError` with `Transport(Box<dyn Error + Send + Sync>)` and `XClientStd` names; the socket crates' identical connect shape; the HTTP API crates bound by `Yields<HttpSend>` only; crate-prefixed Target_Verb coroutines (lists apart); "the crate picks no TLS provider" worded alike; git pins on the `coroutine-v2` branches of io-free, pimalaya-stream and io-http.
