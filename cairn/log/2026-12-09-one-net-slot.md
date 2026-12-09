---
cairn: log
change: the-app-catalogue
landed: 2026-12-09
---

# One net slot, one net group

A follow-up of the-app-catalogue, which stays active. `NetTlsAccept` routed to `slot::Net` but sat outside the `Net` group, so no catalogue module could serve it; datagram sockets were bound through `slot::Datagram` (`NetBind`, `NetSendTo`, `NetWait`) but closed by `NetClose` in `slot::Net`, so no module could own one handle table for both. io-free-hosts' `NetHostStd` said as much: its datagram `Serve` was "for a pump written by hand".

The `Net` group now holds every network request: `NetRead`, `NetWrite`, `NetConnect`, `NetOpen`, `NetTlsUpgrade`, `NetTlsAccept`, `NetClose`, `NetBind`, `NetSendTo` and `NetWait`, all routed to `slot::Net`, and `net_group!` embeds them all. The `Datagram` group (`Datagram`, `DatagramYield`, `DatagramOutput`), `datagram_group!` and `slot::Datagram` are removed; no family crate used them (checked by grep over the repositories, the lanes aside). Coroutine bounds do not change, since they name requests: `NetIo` stays the client's bound, without `NetTlsAccept`, and `DatagramIo` stays. A host matching `NetYield` answers the four new variants or refuses them with a wildcard arm; every vocabulary embedding the `Net` group grows to the size of a `NetWaitFor`, the largest request now in it.

Docs: src/net.rs header, `net_group!`, src/slot.rs, src/net/tls.rs (`NetTlsAccept` in the group, out of `NetIo`), src/net/wait.rs (the size note), src/vocab.rs (no `datagram_group!`). CHANGELOG: one breaking entry, the earlier entries no longer naming the datagram group.

Tests: tests/datagram.rs embeds the `Net` group alone where it embedded both groups; tests/app.rs adds a catalogue whose one module serves the whole group (a stream connected, a socket bound from the same table, TLS accepted on the stream, a wait answered with a datagram on the socket, both closed), which does not compile on the old routing. 168 before, 169 after, plus 8 ignored doctests. Miri passes the whole suite in both aliasing models with the symbolic alignment check (169 each).

Capabilities moved: vocabulary ("A request names its slot": `slot::Net` alone for the network, one table for streams and sockets), requests ("A server accepts TLS with its own settings": in the `Net` group, out of `NetIo`).
