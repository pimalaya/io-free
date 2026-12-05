---
cairn: delta
change: connect-profiles
---

## ADDED Requirements

### Requirement: A connection names its network profile

A connection SHALL ask its endpoint and a `NetProfile`, an opaque number the application assigns to a set of network settings (TLS, proxy). The host SHALL open the stream with the settings of that profile, and SHALL upgrade a stream to TLS with the settings of the profile it was opened with.

#### Scenario: Two backends, two profiles
- GIVEN a host holding profile 0 trusting the system roots and profile 1 trusting a private CA
- WHEN one coroutine connects with profile 0 and another with profile 1
- THEN each stream is verified against the trust of its own profile

## MODIFIED Requirements

## REMOVED Requirements
