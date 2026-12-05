//! What reaches the host of a TLS session through a proxy layer: the
//! certificate name and the application protocols the session asked.

use std::{
    future::Future,
    pin::{Pin, pin},
};

use io_free::{
    buffer::ReadBuffer,
    io::Io,
    net::*,
    pump::{Pump, PumpState},
    vocab,
};

vocab! {
    Session, SessionYield, SessionOutput {
        Connect(NetConnect),
        Write(NetWrite),
    }
}

vocab! {
    Wire, WireYield, WireOutput {
        Read(NetRead),
        Write(NetWrite),
        Connect(NetConnect),
        TlsUpgrade(NetTlsUpgrade),
    }
}

/// An IMAPS session: implicit TLS, then one command.
async fn session(io: Io<Session>) -> Result<(), NetError> {
    let endpoint = NetEndpoint::Tls {
        host: "imap.example.org".into(),
        port: 993,
        alpn: vec!["imap".into()],
    };
    let handle = io.connect(endpoint, NetProfile::default()).await?;
    io.write(handle, &[b"A1 NOOP\r\n"]).await
}

/// An HTTP CONNECT proxy written as a layer: an implicit TLS connect of
/// `inner`, pinned by the caller, becomes a TCP connect to the proxy, a
/// tunnel, then a TLS upgrade, over a buffer lent for the stream's life.
async fn proxy<F>(io: Io<Wire>, inner: Pin<&mut F>, buffer: &mut ReadBuffer) -> F::Output
where
    F: Future<Output = Result<(), NetError>>,
{
    let mut pump = Pump::<Session, _, _>::new(inner, buffer);

    loop {
        match pump.resume() {
            PumpState::Yielded {
                request: ask,
                answer,
            } => {
                let SessionYield::Connect(NetConnectTo {
                    endpoint: NetEndpoint::Tls { host, port, alpn },
                    profile,
                }) = ask
                else {
                    ask.forward(io, answer).await;
                    continue;
                };

                let endpoint = NetEndpoint::Tcp {
                    host: "proxy.example.net".into(),
                    port: 3128,
                };
                let handle = io.connect(endpoint, profile).await?;
                let tunnel = format!("CONNECT {host}:{port} HTTP/1.1\r\n\r\n");
                io.write(handle, &[tunnel.as_bytes()]).await?;
                let established = io.read_until(handle, |mut view| {
                    let data = view.data();
                    let end = data.windows(4).position(|w| w == b"\r\n\r\n")?;
                    view.consume(end + 4);
                    Some(data.starts_with(b"HTTP/1.1 200"))
                });
                assert!(established.await?);
                io.tls_upgrade(handle, host, alpn).await?;
                answer.reply(SessionOutput::Connect(Ok(handle)));
            }
            PumpState::Complete(output) => break output,
        }
    }
}

#[test]
fn a_tls_upgrade_through_a_proxy_names_the_target() {
    let mut buffer = ReadBuffer::new(64, 64);
    let inner = pin!(session(Io::new()));
    let coroutine = pin!(proxy(Io::new(), inner, &mut buffer));
    let mut pump = Pump::<Wire, _, _>::new(coroutine, ReadBuffer::new(64, 64));
    let mut upgrades = Vec::new();

    let output = loop {
        match pump.resume() {
            PumpState::Yielded {
                request: ask,
                answer,
            } => match ask {
                WireYield::Connect(NetConnectTo { endpoint, .. }) => {
                    assert!(matches!(endpoint, NetEndpoint::Tcp { port: 3128, .. }));
                    answer.reply(WireOutput::Connect(Ok(Handle(1))));
                }
                WireYield::Write(_) => answer.reply(WireOutput::Write(Ok(()))),
                WireYield::Read((handle, _)) => {
                    let mut answer = answer;
                    let reply = b"HTTP/1.1 200 Connection established\r\n\r\n";
                    answer.spare(handle).unwrap()[..reply.len()].copy_from_slice(reply);
                    answer.filled(handle, reply.len());
                }
                WireYield::TlsUpgrade(ask) => {
                    upgrades.push(ask);
                    answer.reply(WireOutput::TlsUpgrade(Ok(())));
                }
            },
            PumpState::Complete(output) => break output,
        }
    };

    output.unwrap();
    let alpn = vec![String::from("imap")];
    assert_eq!(upgrades, [(Handle(1), "imap.example.org".into(), alpn)]);
}
