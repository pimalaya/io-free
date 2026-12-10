# io-free [![Coverage](https://img.shields.io/codecov/c/github/pimalaya/io-free/master?style=flat&logo=codecov&logoColor=white)](https://codecov.io/gh/pimalaya/io-free) [![Matrix](https://img.shields.io/badge/chat-%23pimalaya-blue?style=flat&logo=matrix&logoColor=white)](https://matrix.to/#/#pimalaya:matrix.org) [![Mastodon](https://img.shields.io/badge/news-%40pimalaya-blue?style=flat&logo=mastodon&logoColor=white)](https://fosstodon.org/@pimalaya) [![Sponsor](https://img.shields.io/badge/sponsor-pink?style=flat&logo=github-sponsors&logoColor=white)](https://pimalaya.org/sponsor/)

I/O-free, runtime-agnostic coroutine core for Rust

The I/O-free pattern is heavily inspired by [Sans I/O](https://sans-io.readthedocs.io/). It lets you write and compose `no_std` coroutines as plain `async fn`, which yield whenever they need I/O and let the host perform it. In other words, `io-free` is a toolkit for runtime-agnostic libraries: no more dependency on `tokio`, `rustls`, `native-tls` and so on. These dependencies stay at the top, in the host (the app), where they belong.

```rust
use io_free::{
    app,
    io::Io,
    net::{Handle, NetError, NetRead, NetWrite},
    run::Run,
    vocab::Yields,
};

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

/// The net module: canned bytes here, a `TcpStream` or a tokio socket
/// elsewhere.
mod canned {
    use std::io::Read;

    use io_free::{
        app::{self, Serve},
        buffer::HostBuffers,
        net::{Net, NetRead, NetWrite, NetYield},
        pump::Answer,
        slot,
        vocab::Yields,
    };

    pub struct Canned(&'static [u8]);

    impl app::Module<'_> for Canned {
        type Vocab = Net;
        type View = ();

        fn new((): ()) -> Self {
            Self(b"WORLD\r\n")
        }
    }

    impl<V: Yields<NetRead> + Yields<NetWrite>> Serve<Net, V> for Canned {
        fn serve<B: HostBuffers>(&mut self, ask: NetYield, mut answer: Answer<'_, V, B>) {
            match ask {
                NetYield::Write(params) => {
                    print!("> {}", String::from_utf8_lossy(&params.bytes));
                    answer.reply(<V as Yields<NetWrite>>::reply(Ok(())));
                }
                NetYield::Read(params) => {
                    let n = self.0.read(answer.spare(params.handle).unwrap()).unwrap();
                    answer.filled(params.handle, n);
                }
                _ => unimplemented!(),
            }
        }
    }

    pub type Module<'a> = Canned;
    pub type Slot = slot::Net;
}

app! {
    net: canned;
}

fn main() {
    let mut app = App::new(&());
    let reply = app.run(|io| hello(io, Handle(0)));
    println!("< {}", reply.unwrap());
}
```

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

- **Coroutines as `async fn`**: the code asks for reads and writes, it never touches a socket.
- **Any I/O**: the same coroutine runs from std, tokio or a test, with no async runtime.
- **One catalogue for every protocol**: an app declares its modules once with `app!`, and runs the coroutines of all its protocols on them.
- **Swappable modules**: a module is plain Rust serving one slot (network, environment, clock), so an app or a test replaces one in a line.
- **Libraries without clients**: a protocol ships its commands as extension traits over `Run` and `RunAsync`, blocking or async, from one list.
- **Built-in requests**: network, files, clock, random bytes, programs, environment and notifications, so protocols stay `no_std`.
- **Layers**: a coroutine can answer another one's requests (a cipher, HTTP, a proxy) without the host knowing.
- **Bounded memory**: read buffers grow up to a limit you set, and writes go out in chunks of 64 KiB.

## Usage

See documentation at [docs.rs](https://docs.rs/io-free/latest/io_free).

## Examples

See complete examples at [./examples](./examples).

Have also a look at real-world projects built on top of this library:

- [io-smtp](https://github.com/pimalaya/io-smtp): SMTP client and server library for Rust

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
[![Ko-fi](https://img.shields.io/badge/-Ko--fi-ff5e5a?logo=Ko-fi&logoColor=ffffff)](https://ko-fi.com/pimalaya)
[![Buy Me a Coffee](https://img.shields.io/badge/-Buy%20Me%20a%20Coffee-ffdd00?logo=Buy%20Me%20A%20Coffee&logoColor=000000)](https://www.buymeacoffee.com/pimalaya)
[![Liberapay](https://img.shields.io/badge/-Liberapay-f6c915?logo=Liberapay&logoColor=222222)](https://liberapay.com/pimalaya)
[![thanks.dev](https://img.shields.io/badge/-thanks.dev-000000?logo=data:image/svg+xml;base64,PHN2ZyB3aWR0aD0iMjQuMDk3IiBoZWlnaHQ9IjE3LjU5NyIgY2xhc3M9InctMzYgbWwtMiBsZzpteC0wIHByaW50Om14LTAgcHJpbnQ6aW52ZXJ0IiB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciPjxwYXRoIGQ9Ik05Ljc4MyAxNy41OTdINy4zOThjLTEuMTY4IDAtMi4wOTItLjI5Ny0yLjc3My0uODktLjY4LS41OTMtMS4wMi0xLjQ2Mi0xLjAyLTIuNjA2di0xLjM0NmMwLTEuMDE4LS4yMjctMS43NS0uNjc4LTIuMTk1LS40NTItLjQ0Ni0xLjIzMi0uNjY5LTIuMzQtLjY2OUgwVjcuNzA1aC41ODdjMS4xMDggMCAxLjg4OC0uMjIyIDIuMzQtLjY2OC40NTEtLjQ0Ni42NzctMS4xNzcuNjc3LTIuMTk1VjMuNDk2YzAtMS4xNDQuMzQtMi4wMTMgMS4wMjEtMi42MDZDNS4zMDUuMjk3IDYuMjMgMCA3LjM5OCAwaDIuMzg1djEuOTg3aC0uOTg1Yy0uMzYxIDAtLjY4OC4wMjctLjk4LjA4MmExLjcxOSAxLjcxOSAwIDAgMC0uNzM2LjMwN2MtLjIwNS4xNTYtLjM1OC4zODQtLjQ2LjY4Mi0uMTAzLjI5OC0uMTU0LjY4Mi0uMTU0IDEuMTUxVjUuMjNjMCAuODY3LS4yNDkgMS41ODYtLjc0NSAyLjE1NS0uNDk3LjU2OS0xLjE1OCAxLjAwNC0xLjk4MyAxLjMwNXYuMjE3Yy44MjUuMyAxLjQ4Ni43MzYgMS45ODMgMS4zMDUuNDk2LjU3Ljc0NSAxLjI4Ny43NDUgMi4xNTR2MS4wMjFjMCAuNDcuMDUxLjg1NC4xNTMgMS4xNTIuMTAzLjI5OC4yNTYuNTI1LjQ2MS42ODIuMTkzLjE1Ny40MzcuMjYuNzMyLjMxMi4yOTUuMDUuNjIzLjA3Ni45ODQuMDc2aC45ODVabTE0LjMxNC03LjcwNmgtLjU4OGMtMS4xMDggMC0xLjg4OC4yMjMtMi4zNC42NjktLjQ1LjQ0NS0uNjc3IDEuMTc3LS42NzcgMi4xOTVWMTQuMWMwIDEuMTQ0LS4zNCAyLjAxMy0xLjAyIDIuNjA2LS42OC41OTMtMS42MDUuODktMi43NzQuODloLTIuMzg0di0xLjk4OGguOTg0Yy4zNjIgMCAuNjg4LS4wMjcuOTgtLjA4LjI5Mi0uMDU1LjUzOC0uMTU3LjczNy0uMzA4LjIwNC0uMTU3LjM1OC0uMzg0LjQ2LS42ODIuMTAzLS4yOTguMTU0LS42ODIuMTU0LTEuMTUydi0xLjAyYzAtLjg2OC4yNDgtMS41ODYuNzQ1LTIuMTU1LjQ5Ny0uNTcgMS4xNTgtMS4wMDQgMS45ODMtMS4zMDV2LS4yMTdjLS44MjUtLjMwMS0xLjQ4Ni0uNzM2LTEuOTgzLTEuMzA1LS40OTctLjU3LS43NDUtMS4yODgtLjc0NS0yLjE1NXYtMS4wMmMwLS40Ny0uMDUxLS44NTQtLjE1NC0xLjE1Mi0uMTAyLS4yOTgtLjI1Ni0uNTI2LS40Ni0uNjgyYTEuNzE5IDEuNzE5IDAgMCAwLS43MzctLjMwNyA1LjM5NSA1LjM5NSAwIDAgMC0uOTgtLjA4MmgtLjk4NFYwaDIuMzg0YzEuMTY5IDAgMi4wOTMuMjk3IDIuNzc0Ljg5LjY4LjU5MyAxLjAyIDEuNDYyIDEuMDIgMi42MDZ2MS4zNDZjMCAxLjAxOC4yMjYgMS43NS42NzggMi4xOTUuNDUxLjQ0NiAxLjIzMS42NjggMi4zNC42NjhoLjU4N3oiIGZpbGw9IiNmZmYiLz48L3N2Zz4=)](https://thanks.dev/u/gh/soywod)
[![PayPal](https://img.shields.io/badge/-PayPal-0079c1?logo=PayPal&logoColor=ffffff)](https://www.paypal.com/paypalme/soywod)
