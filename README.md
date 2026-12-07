# io-free [![Coverage](https://img.shields.io/codecov/c/github/pimalaya/io-free/master?style=flat&logo=codecov&logoColor=white)](https://codecov.io/gh/pimalaya/io-free) [![Matrix](https://img.shields.io/badge/chat-%23pimalaya-blue?style=flat&logo=matrix&logoColor=white)](https://matrix.to/#/#pimalaya:matrix.org) [![Mastodon](https://img.shields.io/badge/news-%40pimalaya-blue?style=flat&logo=mastodon&logoColor=white)](https://fosstodon.org/@pimalaya) [![Sponsor](https://img.shields.io/badge/sponsor-pink?style=flat&logo=github-sponsors&logoColor=white)](https://pimalaya.org/sponsor/)

Write a network or file protocol once, as plain `async fn`, and run it on any I/O

A protocol lib usually picks the I/O for you: blocking std, tokio, async-std, etc. Pick one, and users of another need a second implementation, or a runtime they don't want. Tests need a socket, or a mock of one.

With io-free, the protocol code does no I/O at all. It is a plain `async fn` that *asks* for reads and writes (also connections, TLS upgrades, files, the clock, random bytes) and gets the answers back. Whoever runs it does the real I/O:

- a blocking loop over a std `TcpStream`;
- a tokio task over a tokio socket;
- a test feeding canned bytes, with no socket at all.

The same protocol code runs in all three, unchanged. No async runtime is needed, and the lib is `no_std` (with `alloc`). Pimalaya's protocol libs are built on it: [io-smtp](https://github.com/pimalaya/io-smtp), [io-imap](https://github.com/pimalaya/io-imap) and the other [`io-*`](https://github.com/pimalaya) crates.

Here is a protocol saying hello and reading the reply line, and the loop running it on canned bytes ([examples/hello.rs](./examples/hello.rs), run it with `cargo run --example hello`):

```rust
use std::{io::Read, pin::pin};

use io_free::{
    buffer::ReadBuffer,
    io::Io,
    net::{Handle, NetError, NetRead, NetWrite},
    pump::{Pump, PumpState},
    vocab,
    vocab::Yields,
};

vocab! {
    App, AppYield, AppOutput {
        Read(NetRead),
        Write(NetWrite),
    }
}

/// The protocol: no socket, no runtime, only requests.
async fn hello<V>(io: Io<V>, stream: Handle) -> Result<String, NetError>
where
    V: Yields<NetWrite> + Yields<NetRead>,
{
    io.write(stream, &[b"HELLO\r\n"]).await?;

    io.read_until(stream, |mut view| {
        let end = view.data().windows(2).position(|crlf| crlf == b"\r\n")?;
        let line = String::from_utf8_lossy(&view.data()[..end]).into_owned();
        view.consume(end + 2);
        Some(line)
    })
    .await
}

/// The host: canned bytes here, a `TcpStream` or a tokio socket elsewhere.
fn main() {
    let mut peer: &[u8] = b"WORLD\r\n";
    let mut buffer = ReadBuffer::new(1024, 64 * 1024);

    let coroutine = pin!(hello(Io::<App>::new(), Handle(0)));
    let mut pump = Pump::<App, _, _>::new(coroutine, &mut buffer);

    let reply = loop {
        match pump.resume() {
            PumpState::Yielded {
                request,
                mut answer,
            } => match request {
                AppYield::Write((_, bytes)) => {
                    print!("> {}", String::from_utf8_lossy(&bytes));
                    answer.reply(AppOutput::Write(Ok(())));
                }
                AppYield::Read((stream, _)) => {
                    let n = peer.read(answer.spare(stream).unwrap()).unwrap();
                    answer.filled(stream, n);
                }
            },
            PumpState::Complete(reply) => break reply,
        }
    };

    println!("< {}", reply.unwrap());
}
```

A real host does the same with its own streams: only the two arms of the `match` change.

## Table of contents

- [Features](#features)
- [Usage](#usage)
- [Examples](#examples)
- [AI policy](https://github.com/pimalaya/.github/blob/master/AI_POLICY.md)
- [License](#license)
- [Social](#social)
- [Contributing](./CONTRIBUTING.md)
- [Sponsoring](#sponsoring)

## Features

- **Protocols as `async fn`**: the code asks for reads and writes, it never touches a socket.
- **Any I/O**: the same coroutine runs from std, tokio or a test, with no async runtime.
- **One host for every protocol**: an app lists the requests it answers once, and all its protocols share them.
- **Built-in requests**: network, files, clock, random bytes and programs, so protocols stay `no_std`.
- **Layers**: a coroutine can answer another one's requests (a cipher, HTTP, a proxy) without the host knowing.
- **Bounded memory**: read buffers grow up to a limit you set, and writes go out in chunks of 64 KiB.

## Usage

See documentation at [docs.rs](https://docs.rs/io-free/latest/io_free).

## Examples

The hello example lives in [./examples](./examples). The tests demonstrate real usage at [./tests](./tests): layers, datagrams, files, TLS.

## License

This project is licensed under either of:

- [MIT license](LICENSE-MIT)
- [Apache License, Version 2.0](LICENSE-APACHE)

## Social

- Chat on [Matrix](https://matrix.to/#/#pimalaya:matrix.org)
- News on [Mastodon](https://fosstodon.org/@pimalaya) or [RSS](https://fosstodon.org/@pimalaya.rss)
- Mail at [pimalaya.org@posteo.net](mailto:pimalaya.org@posteo.net)

## Sponsoring

[![nlnet](https://nlnet.nl/logo/banner-160x60.png)](https://nlnet.nl/)

Special thanks to the [NLnet foundation](https://nlnet.nl/) and the [European Commission](https://www.ngi.eu/) that have been financially supporting the project for years:

- 2022 → 2023: [NGI Assure](https://nlnet.nl/project/Himalaya/)
- 2023 → 2024: [NGI Zero Entrust](https://nlnet.nl/project/Pimalaya/)
- 2024 → 2026: [NGI Zero Core](https://nlnet.nl/project/Pimalaya-PIM/)
- 2026 → 2027: [NGI Zero Commons Fund](https://nlnet.nl/project/Pimalaya-pimdir/)

This program is part of Pimalaya, free software funded entirely by grants and donations. If you find it useful, consider [sponsoring](https://pimalaya.org/sponsor/) its development:

[![GitHub](https://img.shields.io/badge/-GitHub%20Sponsors-fafbfc?logo=GitHub%20Sponsors)](https://github.com/sponsors/soywod)
[![Ko-fi](https://img.shields.io/badge/-Ko--fi-ff5e5a?logo=Ko-fi&logoColor=ffffff)](https://ko-fi.com/soywod)
[![Buy Me a Coffee](https://img.shields.io/badge/-Buy%20Me%20a%20Coffee-ffdd00?logo=Buy%20Me%20A%20Coffee&logoColor=000000)](https://www.buymeacoffee.com/soywod)
[![Liberapay](https://img.shields.io/badge/-Liberapay-f6c915?logo=Liberapay&logoColor=222222)](https://liberapay.com/soywod)
[![thanks.dev](https://img.shields.io/badge/-thanks.dev-000000?logo=data:image/svg+xml;base64,PHN2ZyB3aWR0aD0iMjQuMDk3IiBoZWlnaHQ9IjE3LjU5NyIgY2xhc3M9InctMzYgbWwtMiBsZzpteC0wIHByaW50Om14LTAgcHJpbnQ6aW52ZXJ0IiB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciPjxwYXRoIGQ9Ik05Ljc4MyAxNy41OTdINy4zOThjLTEuMTY4IDAtMi4wOTItLjI5Ny0yLjc3My0uODktLjY4LS41OTMtMS4wMi0xLjQ2Mi0xLjAyLTIuNjA2di0xLjM0NmMwLTEuMDE4LS4yMjctMS43NS0uNjc4LTIuMTk1LS40NTItLjQ0Ni0xLjIzMi0uNjY5LTIuMzQtLjY2OUgwVjcuNzA1aC41ODdjMS4xMDggMCAxLjg4OC0uMjIyIDIuMzQtLjY2OC40NTEtLjQ0Ni42NzctMS4xNzcuNjc3LTIuMTk1VjMuNDk2YzAtMS4xNDQuMzQtMi4wMTMgMS4wMjEtMi42MDZDNS4zMDUuMjk3IDYuMjMgMCA3LjM5OCAwaDIuMzg1djEuOTg3aC0uOTg1Yy0uMzYxIDAtLjY4OC4wMjctLjk4LjA4MmExLjcxOSAxLjcxOSAwIDAgMC0uNzM2LjMwN2MtLjIwNS4xNTYtLjM1OC4zODQtLjQ2LjY4Mi0uMTAzLjI5OC0uMTU0LjY4Mi0uMTU0IDEuMTUxVjUuMjNjMCAuODY3LS4yNDkgMS41ODYtLjc0NSAyLjE1NS0uNDk3LjU2OS0xLjE1OCAxLjAwNC0xLjk4MyAxLjMwNXYuMjE3Yy44MjUuMyAxLjQ4Ni43MzYgMS45ODMgMS4zMDUuNDk2LjU3Ljc0NSAxLjI4Ny43NDUgMi4xNTR2MS4wMjFjMCAuNDcuMDUxLjg1NC4xNTMgMS4xNTIuMTAzLjI5OC4yNTYuNTI1LjQ2MS42ODIuMTkzLjE1Ny40MzcuMjYuNzMyLjMxMi4yOTUuMDUuNjIzLjA3Ni45ODQuMDc2aC45ODVabTE0LjMxNC03LjcwNmgtLjU4OGMtMS4xMDggMC0xLjg4OC4yMjMtMi4zNC42NjktLjQ1LjQ0NS0uNjc3IDEuMTc3LS42NzcgMi4xOTVWMTQuMWMwIDEuMTQ0LS4zNCAyLjAxMy0xLjAyIDIuNjA2LS42OC41OTMtMS42MDUuODktMi43NzQuODloLTIuMzg0di0xLjk4OGguOTg0Yy4zNjIgMCAuNjg4LS4wMjcuOTgtLjA4LjI5Mi0uMDU1LjUzOC0uMTU3LjczNy0uMzA4LjIwNC0uMTU3LjM1OC0uMzg0LjQ2LS42ODIuMTAzLS4yOTguMTU0LS42ODIuMTU0LTEuMTUydi0xLjAyYzAtLjg2OC4yNDgtMS41ODYuNzQ1LTIuMTU1LjQ5Ny0uNTcgMS4xNTgtMS4wMDQgMS45ODMtMS4zMDV2LS4yMTdjLS44MjUtLjMwMS0xLjQ4Ni0uNzM2LTEuOTgzLTEuMzA1LS40OTctLjU3LS43NDUtMS4yODgtLjc0NS0yLjE1NXYtMS4wMmMwLS40Ny0uMDUxLS44NTQtLjE1NC0xLjE1Mi0uMTAyLS4yOTgtLjI1Ni0uNTI2LS40Ni0uNjgyYTEuNzE5IDEuNzE5IDAgMCAwLS43MzctLjMwNyA1LjM5NSA1LjM5NSAwIDAgMC0uOTgtLjA4MmgtLjk4NFYwaDIuMzg0YzEuMTY5IDAgMi4wOTMuMjk3IDIuNzc0Ljg5LjY4LjU5MyAxLjAyIDEuNDYyIDEuMDIgMi42MDZ2MS4zNDZjMCAxLjAxOC4yMjYgMS43NS42NzggMi4xOTUuNDUxLjQ0NiAxLjIzMS42NjggMi4zNC42NjhoLjU4N3oiIGZpbGw9IiNmZmYiLz48L3N2Zz4=)](https://thanks.dev/soywod)
[![PayPal](https://img.shields.io/badge/-PayPal-0079c1?logo=PayPal&logoColor=ffffff)](https://www.paypal.com/paypalme/soywod)
