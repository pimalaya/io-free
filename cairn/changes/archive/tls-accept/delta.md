---
cairn: delta
change: tls-accept
---

The added requirement goes to cairn/spec/requests.md, after "A TLS session names its target and its protocols"; the modified one is in cairn/spec/buffers.md.

## ADDED Requirements

### Requirement: A server accepts TLS with its own settings

`NetTlsAccept` SHALL ask the server side of a TLS handshake on an open stream, naming the stream and the application protocols the coroutine accepts through ALPN, most preferred first, none skipping ALPN. The host SHALL handshake with its own server settings (certificate, key, client authentication), which the request SHALL NOT carry. The request SHALL fail as any network request, SHALL implement `Forward`, its protocols going down as asked, and SHALL stay out of the `Net` group and of `NetIo`, which every client vocabulary carries: a server's vocabulary SHALL list it as an entry of its own.

#### Scenario: STARTTLS on a server
- GIVEN an SMTP server coroutine reading STARTTLS and answering that it is ready
- WHEN it accepts TLS with `Io::tls_accept`, accepting `smtp`
- THEN the host receives the stream and `smtp`, and no certificate name

#### Scenario: A server accept through a layer
- GIVEN a layer forwarding every request of a server coroutine below
- WHEN the coroutine accepts TLS
- THEN the host below receives the accept with the protocols the coroutine asked

## MODIFIED Requirements

### Requirement: No unread byte crosses a TLS upgrade

`Io::tls_upgrade` and `Io::tls_accept` SHALL refuse the handshake with `NetError::Failed`, its source `TlsUpgradeUnread`, while the stream holds any unread byte, and the host SHALL NOT see it. Through a layer, each level SHALL check its own buffer.

#### Scenario: Plaintext past the reply to STARTTLS
- GIVEN a read bringing the reply to STARTTLS and bytes past it
- WHEN the coroutine consumes the reply and asks the upgrade
- THEN it gets the refusal and the host receives no upgrade

#### Scenario: Plaintext pipelined past STARTTLS
- GIVEN a server reading STARTTLS and a command pipelined after it in one read
- WHEN the server consumes STARTTLS and accepts TLS
- THEN it gets the refusal and the host receives no accept

#### Scenario: Plaintext left below a layer
- GIVEN a layer whose buffer holds the reply only, the bytes past it waiting below
- WHEN the inner coroutine, seeing no unread byte, asks the upgrade or the accept
- THEN the layer refuses it and the host receives no handshake

## REMOVED Requirements
