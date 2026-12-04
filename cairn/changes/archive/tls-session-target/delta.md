---
cairn: delta
change: tls-session-target
---

## ADDED Requirements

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

## MODIFIED Requirements

## REMOVED Requirements
