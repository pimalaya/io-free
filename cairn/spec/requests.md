---
cairn: spec
capability: requests
status: current
---

# Requests

Where the built-in requests live, how they fail, tell time and draw random bytes: the network and filesystem ones answer a `Result` the host fills, and time and randomness come from the host, so coroutines stay `no_std` with no clock and no source of randomness of their own.

### Requirement: Requests live in the module of their group

Each request SHALL live in the module of its group, the path naming its domain then its target: streams in `net` (read, write, close), with `net::connect`, `net::tls`, `net::wait` and `net::datagram`; files, directories and paths in `fs::file`, `fs::dir` and `fs::path`; `time`, `random`, `process`, `env` and `notify` alone. Each group's `Io` methods SHALL live beside its requests, the `io` module keeping the token and `Io::r#yield`, and each request's `Route` beside its definition. No module SHALL re-export another's items.

#### Scenario: A wait imported
- GIVEN a coroutine asking a wait
- WHEN it imports the request
- THEN it names `io_free::net::wait::NetWait`, and `Io::wait` comes with the token

### Requirement: A request names what it asks

A request asking more than one value SHALL ask a struct named after it with the `Params` suffix, one public field per value, never a tuple; a reply carrying more than one value besides its error SHALL carry a struct named after its request with the `Data` suffix. A host SHALL read the fields by name.

#### Scenario: A read answered
- GIVEN a host answering `AppYield::Read(params)`
- WHEN it fills the stream's buffer
- THEN it names the stream `params.handle` and the timeout `params.timeout`

#### Scenario: A bind answered
- GIVEN a host binding a datagram socket
- WHEN it replies
- THEN it answers a `NetBindData` naming the socket's `handle` and its `local` address

### Requirement: Network requests fail without ending the coroutine

Every network reply SHALL be a `Result` over `NetError`. The host SHALL be able to answer any network request with an error instead of dropping the pump, and the coroutine SHALL receive it at the request it asked. A `Failed` error SHALL keep the host's error whole: its source SHALL be that error, so its chain and its concrete type survive. The end of a stream SHALL NOT be an error for a plain read; `Io::read_until` SHALL fail with `Eof` when the stream ends before its closure completed.

#### Scenario: A read failing mid-command
- GIVEN a coroutine awaiting a read
- WHEN the host answers it with a failed I/O error
- THEN the coroutine gets `NetError::Failed`, whose source downcasts to the host's error

#### Scenario: A read interrupted
- GIVEN a coroutine awaiting a read with bytes left unread in the buffer
- WHEN the host answers it `Interrupted`
- THEN the coroutine gets the error and the buffer keeps every unread byte

#### Scenario: A read timing out
- GIVEN a coroutine reading with a timeout
- WHEN the host sees the timeout pass
- THEN it answers `TimedOut`, having received the timeout with the request

### Requirement: A zero read timeout reads only what is there

A network read asking a zero timeout SHALL take only the bytes, or the end of the stream, already there on the stream when the host reads, waiting for none: with none, the host SHALL answer `TimedOut` at once, arming no timer. The bytes an earlier read left unread in the buffer SHALL NOT count, the host answering from the stream, not from the buffer it lent: a coroutine asking whether any byte is there SHALL peek first, as io-http's reuse probe does. A TLS stream MAY fall short in two cases, both true of pimalaya-stream's `NetHost` on Rustls: plaintext the session just decrypted MAY wait for the next read when the session's pending records cannot be written (a full send buffer), the read answering `TimedOut`; and a peer closing without close_notify MAY read as `Failed`, a truncation, rather than as the end of the stream (Native TLS reads it as the end).

#### Scenario: An idle connection checked before reuse
- GIVEN a connection on which the peer sent nothing and which it did not close
- WHEN a coroutine reads it with a zero timeout
- THEN the host answers `TimedOut` without waiting

#### Scenario: Unread bytes and a zero timeout
- GIVEN a stream whose buffer holds bytes an earlier read left unread, and on which nothing new came
- WHEN a coroutine reads it with a zero timeout
- THEN the host answers `TimedOut`, and the coroutine peeking first sees the unread bytes without asking the host

### Requirement: Time is asked of the host

The `time` module SHALL offer `TimeNow`, a monotonic duration since an origin of the host's, and `TimeSleep`, which the host MAY interrupt. Coroutines SHALL need no clock of their own.

#### Scenario: A sleep interrupted
- GIVEN a coroutine sleeping
- WHEN the host interrupts it
- THEN the coroutine gets `TimeInterrupted`

### Requirement: Random bytes are asked of the host

The `random` module SHALL offer `RandomBytes`, which asks a number of bytes: the host SHALL reply with exactly that many, drawn from a cryptographically secure source, or with a `RandomError`. A host without such a source SHALL answer `Unavailable`, never bytes from a weaker one, and a source failing SHALL be `Failed`, keeping the host's error whole as its source. `Io::random_bytes` SHALL fail with `Length` when the host gave another number of bytes than asked, so a short reply never reaches the coroutine as its bytes. `RandomError` SHALL be `#[non_exhaustive]`. Coroutines SHALL need no source of randomness of their own, and the core SHALL name the request only, depending on no crate to answer it. The request SHALL implement `Forward`, its reply going up as is.

#### Scenario: A nonce drawn
- GIVEN a coroutine needing an 18-byte nonce
- WHEN it asks `Io::random_bytes(18)`
- THEN the host is asked 18 bytes once, and the coroutine gets the 18 bytes it drew

#### Scenario: A host without a source
- GIVEN a host with no cryptographically secure source
- WHEN a coroutine asks random bytes
- THEN the host answers `RandomError::Unavailable`, and the coroutine fails its exchange instead of the host panicking

#### Scenario: A short reply
- GIVEN a coroutine asking 16 random bytes
- WHEN the host answers 4
- THEN the coroutine gets `RandomError::Length { asked: 16, given: 4 }`

### Requirement: An interruption stops the coroutine

`NetError::Interrupted` and `TimeInterrupted` SHALL mean that the host wants the coroutine to stop: a coroutine receiving one SHALL return at once, never absorb it and go on. Whether its stream stays usable SHALL be the protocol's to document: an interruption while waiting idle may leave the stream clean, one in the middle of an exchange leaves it to be closed.

#### Scenario: An interruption mid-exchange
- GIVEN a coroutine waiting for the reply of a command it sent
- WHEN the host answers its read `Interrupted`
- THEN the coroutine returns the error at once and its caller closes the stream

#### Scenario: An interruption while idle
- GIVEN a coroutine waiting for unsolicited data between exchanges
- WHEN the host interrupts its read or its sleep
- THEN the coroutine returns at once, the stream clean for the protocol to end or reuse

### Requirement: A TLS session names its target and its protocols

A TLS upgrade SHALL ask the stream, the name the server's certificate must carry and the application protocols offered through ALPN; an implicit TLS endpoint SHALL carry its ALPN protocols beside its host, which is the certificate name. The host SHALL verify the asked name, never the one it connected to, and SHALL offer the asked protocols, none skipping ALPN. A host unable to verify the asked name SHALL fail the request.

#### Scenario: An upgrade through a proxy layer
- GIVEN a layer opening an implicit TLS session to `imap.example.org` through an HTTP CONNECT proxy
- WHEN it connects to the proxy in TCP, tunnels, then upgrades
- THEN the upgrade asks `imap.example.org` and the session's ALPN protocols, so the host never verifies the proxy's name

#### Scenario: One host for several protocols
- GIVEN a host shared by coroutines of two protocols
- WHEN each opens a TLS session
- THEN each request carries its own ALPN protocols, and the host offers those of the session that asked

### Requirement: A server accepts TLS with its own settings

`NetTlsAccept` SHALL ask the server side of a TLS handshake on an open stream, naming the stream and the application protocols the coroutine accepts through ALPN, most preferred first, none skipping ALPN. The host SHALL handshake with its own server settings (certificate, key, client authentication), which the request SHALL NOT carry. The request SHALL fail as any network request, SHALL implement `Forward`, its protocols going down as asked. It SHALL belong to the `Net` group and route to `slot::Net`, served by the module owning the stream, and SHALL stay out of `NetIo`, which client coroutines are bounded by: a client never accepts TLS.

#### Scenario: STARTTLS on a server
- GIVEN an SMTP server coroutine reading STARTTLS and answering that it is ready
- WHEN it accepts TLS with `Io::tls_accept`, accepting `smtp`
- THEN the host receives the stream and `smtp`, and no certificate name

#### Scenario: A server accept through a layer
- GIVEN a layer forwarding every request of a server coroutine below
- WHEN the coroutine accepts TLS
- THEN the host below receives the accept with the protocols the coroutine asked

### Requirement: Datagrams keep their boundaries

A datagram socket SHALL be bound with `NetBind` and SHALL send with `NetSendTo`, whose reply hands the emptied buffer back so that sending at packet rate allocates nothing. The host SHALL send a datagram whole or fail. A datagram received SHALL reach the coroutine whole and alone, in one wake carrying its peer: what the coroutine leaves unconsumed SHALL be dropped once the wake returns, so the next wake starts on the next datagram. A layer SHALL move a datagram up whole, or drop it and fail the inner wait with `NetError::BufferFull` when its buffer cannot hold it, never cut it.

#### Scenario: A datagram half read
- GIVEN a coroutine consuming 2 bytes of a 4-byte datagram
- WHEN the next datagram, of 2 bytes, comes
- THEN the coroutine sees those 2 bytes only, and the buffer holds nothing once it returns

#### Scenario: A datagram larger than a layer's buffer
- GIVEN a layer whose buffer holds at most 4 bytes
- WHEN a 9-byte datagram comes below, then a 4-byte one
- THEN the inner wait fails with `BufferFull`, and the next wait sees the 4-byte datagram alone

#### Scenario: A send buffer handed back
- GIVEN a coroutine sending a datagram from a buffer of its own
- WHEN the host answers the send
- THEN the coroutine gets that buffer back, emptied, its capacity kept

### Requirement: A wait is asked again after every wake

`NetWait` SHALL end at the first of a datagram or a stream's bytes on one of its handles (at most `NET_WAIT_HANDLES`), its deadline, or a notification. The deadline SHALL be absolute, on the host's clock (`TimeNow`). Each wake the host answers SHALL carry the host's clock, so a coroutine keeps its timers as values, asks the wait again after each wake with its earliest deadline, and leaves nothing in flight to cancel. A wake the pump answers itself SHALL carry no clock (`None`), the host not having been asked. A `NetFilter` SHALL describe the datagrams a wait takes as plain data (a peer compared by address and port, a first-byte range, bytes at an offset), which a host or a layer applies without running the coroutine; bytes of a stream SHALL never be filtered.

#### Scenario: A retransmission timer
- GIVEN a coroutine waiting for a response until a deadline it computed from the last wake's clock
- WHEN the deadline passes with nothing received
- THEN the host answers `Deadline` with its clock, and the coroutine retransmits and waits again with its next deadline

#### Scenario: A peer's flow label changing
- GIVEN a wait filtering datagrams from an IPv6 peer
- WHEN a datagram comes from that address and port with another flow label
- THEN the filter takes it

### Requirement: A notification is not an interruption

`NetWoken::Notified` SHALL mean that the application has something for the coroutine, to ask with a request of its own: the coroutine SHALL go on. Only `NetError::Interrupted` SHALL stop a waiting coroutine.

#### Scenario: A notification while waiting
- GIVEN a coroutine waiting on its socket
- WHEN the host answers the wait `Notified`
- THEN the coroutine asks what it was notified of and waits again

### Requirement: A connection names its network profile

A connection SHALL ask a `NetConnectTo`, its endpoint and a `NetProfile`, an opaque number the application assigns to a set of TLS settings (trusted certificates, client certificate, provider). The host SHALL open the stream with the settings of that profile, and SHALL upgrade a stream to TLS with the settings of the profile it was opened with. A proxy SHALL NOT be a profile setting: a net module's coroutine decides it.

#### Scenario: Two backends, two profiles
- GIVEN a host holding profile 0 trusting the system roots and profile 1 trusting a private CA
- WHEN one coroutine connects with profile 0 and another with profile 1
- THEN each stream is verified against the trust of its own profile

### Requirement: Filesystem requests name one path each

The `fs` module SHALL offer one request per filesystem operation, each naming one path (two for a rename or a copy), never a set of paths: whole files read and written, ranges read and written at an offset, files truncated, removed, copied and synced, directories read, created with their parents, removed (empty or recursively) and synced, paths renamed, their metadata read and canonicalized. A path SHALL be a `String` whose components are separated by `/`, which a host passes to its filesystem as is, except for `FsFileRead` and `FsPathMeta`, the two requests a path given by the user reaches (a configuration file named on the command line), whose path SHALL be an `FsPath`: the bytes of the platform's spelling (`OsStr::as_encoded_bytes`, bytes on Unix, WTF-8 on Windows), a text path converting into one as is (`From<String>`, `From<&str>`), shown lossily, so a path that is not UTF-8 reaches its file exactly. A directory's entries SHALL carry their names only, a name that is not valid UTF-8 converted lossily (a request naming that lossy name reaches the file which has it, if any, never the entry listed), their kind with symbolic links followed, and whether the entry is itself a link: a symbolic link leading nowhere SHALL be `Missing` with `link` set, and an entry renamed or removed between the listing and the reading of its kind SHALL be `Missing` with `link` unset, a link included. The group SHALL embed in a vocabulary as `Fs(group io_free::fs_group)`, and every request SHALL implement `Forward`, so the group forwards from any vocabulary embedding it. Locks, the clock, randomness and the identity of the process SHALL NOT be filesystem requests.

#### Scenario: A batch of paths
- GIVEN a coroutine needing the content of three files
- WHEN it reads them
- THEN it asks three `FsFileRead`, each answered on its own

#### Scenario: A path that is not UTF-8
- GIVEN an `FsPath` holding the byte `0xFF`
- WHEN a coroutine asks `FsPathMeta` then `FsFileRead` of it
- THEN the host receives the same bytes in both, and the path shows with U+FFFD in place of the byte

#### Scenario: A layer over a filesystem coroutine
- GIVEN a layer answering the clock itself and forwarding the filesystem group below
- WHEN its inner coroutine asks every filesystem request then the clock
- THEN each request reaches the host below with what it asked, and each reply the inner coroutine as the host gave it

### Requirement: Filesystem requests fail without ending the coroutine

Every filesystem reply SHALL be a `Result` over `FsError`: `NotFound` for a missing path or parent, a file standing where a directory is expected counting as missing (a directory renamed over a file is no missing path: it fails with `Failed`), `AlreadyExists` for a path taken, `PermissionDenied`, `Replaced` when the path no longer leads to the file the host holds open at it, `Interrupted` when the host wants the coroutine to stop, and `Failed` keeping the host's error whole as its source. A missing path SHALL fail with `NotFound`, never be answered as an empty directory or a missing flag, so the coroutine decides what it means. A host holding a file open across requests (for a lock taken on it) SHALL answer `Replaced` to a request on the path it was held at once that path leads elsewhere or nowhere, the request having read and written nothing, so a coroutine tells it without knowing the host's own error type. `FsFallible` SHALL build the failed reply of any request of the group.

#### Scenario: A file read failing
- GIVEN a coroutine reading a file
- WHEN the host answers it with its own I/O error
- THEN the coroutine gets `FsError::Failed`, whose source downcasts to the host's error

#### Scenario: A directory missing
- GIVEN a coroutine listing a directory that does not exist
- WHEN the host answers
- THEN the coroutine gets `FsError::NotFound`, and lists nothing if that is what a missing directory means to it

#### Scenario: A file as a parent
- GIVEN a file `f`
- WHEN a coroutine reads the metadata of `f/cur`
- THEN it gets `FsError::NotFound`

#### Scenario: A locked file replaced
- GIVEN a host holding a file open at a path, and another program renaming a new file over that path
- WHEN a coroutine writes a range at that path
- THEN the host answers `FsError::Replaced` and writes nothing, and the coroutine stops its update, on a host without std too

### Requirement: The error enums may grow

`NetError` and `FsError` SHALL be `#[non_exhaustive]`: a variant MAY be added in a minor release, and a consumer matching one of them SHALL keep a wildcard arm.

#### Scenario: A variant added
- GIVEN a consumer matching `FsError` with a wildcard arm
- WHEN a release adds a variant
- THEN the consumer builds unchanged, the new failure taking its wildcard arm

### Requirement: A file is written whole or at a range

`FsFileWrite` SHALL write a file's whole content, creating it or emptying the one there (`Create`), creating it only when none is there in one step (`CreateNew`, failing with `AlreadyExists`), or emptying an existing one only (`Truncate`, failing with `NotFound`), and SHALL create it readable and writable by its owner alone when asked `private`, where the platform has such permissions. `FsFileReadRange` SHALL read at most the asked length from an offset, fewer bytes meaning the end of the file. `FsFileWriteRange` SHALL write into an existing file at an offset, extending it past its end, and a write starting at or past the end that fails SHALL leave the file at its former length. `FsFileCopy` onto the file itself, both paths leading to one file however spelled, SHALL be refused with `Failed`, the file left whole.

#### Scenario: A temporary file
- GIVEN a coroutine needing a private file of its own beside another
- WHEN it writes a name of its choosing with `CreateNew` and `private`
- THEN the file is created for its owner alone, or the request fails with `AlreadyExists` and the file there is untouched

#### Scenario: An append failing
- GIVEN a file of 100 bytes
- WHEN a write at offset 100 fails midway
- THEN the file is 100 bytes long again

#### Scenario: A file copied onto itself
- GIVEN a file holding `hello`
- WHEN a coroutine copies it to another spelling of its own path
- THEN the host answers `Failed`, and the file still holds `hello`

### Requirement: The environment is asked of the host

`EnvGet` SHALL ask the value of one environment variable, answered `Ok(None)` when unset and `Err(EnvGetError::NotUnicode)` when set to a value that is not valid Unicode, so a coroutine tells the two apart (the system's proxy fails on the latter, naming the variable), routed to `slot::Env`, asked with `Io::env_get`. It SHALL implement `Forward`, its reply going up as is.

#### Scenario: A proxy named by the environment
- GIVEN a net module's front deciding a connection's route
- WHEN it connects
- THEN it asks the proxy variable through `EnvGet` before opening any stream

#### Scenario: A value that is not valid Unicode
- GIVEN a host whose variable holds bytes that are not UTF-8
- WHEN a coroutine asks it through `EnvGet`
- THEN it gets `EnvGetError::NotUnicode`, never `None`

### Requirement: Notifications are asked of the host

`NotifySend` SHALL ask the host to show one notification, a summary, a body and an optional sound named by the freedesktop sound naming specification (`NotifySendParams::sound_name`, such as `alarm-clock-elapsed`), routed to `slot::Notify`, asked with `Io::notify_send(params)`. Its reply SHALL be a `Result` over `NotifySendError`: `Unavailable` when no notification service answers, `Failed` keeping the host's error whole as its source; the coroutine SHALL go on. It SHALL implement `Forward`, its reply going up as is.

#### Scenario: No notification service
- GIVEN a host with no notification service
- WHEN a coroutine asks `NotifySend`
- THEN it gets `NotifySendError::Unavailable` and goes on

#### Scenario: An alarm asking its sound
- GIVEN a coroutine asking `NotifySend` with `sound_name` set to `alarm-clock-elapsed`
- WHEN its notify module answers it
- THEN the module sees the sound name with the summary and the body

### Requirement: A connection is opened as configured, a stream as asked

`NetConnect` SHALL ask a connection to an endpoint as the application's configuration says, through a proxy or not: what libraries ask. `NetOpen` SHALL ask a stream to the endpoint itself, the pair of `NetClose`: what a net module's coroutine asks once it decided the route, served by a plain host. Both SHALL ask a `NetConnectTo` and SHALL never be refused. `NetOpen` SHALL join the `Net` group and route to `slot::Net`, asked with `Io::open`, implement `NetFallible` and `Forward`, and stay out of `NetIo`; `NetOpenIo` SHALL be the stream requests with `NetOpen` in place of `NetConnect`, the bound of a decision coroutine, which can then not ask the request its module fronts.

#### Scenario: A decision coroutine asking a connect
- GIVEN a decision coroutine bounded by `NetOpenIo`
- WHEN it asks `Io::connect`
- THEN it fails to compile
