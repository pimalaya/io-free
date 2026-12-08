//! # Hello
//!
//! A coroutine saying hello and reading the reply line, driven by a host
//! answering from canned bytes. README.md shows this file as is.

use std::{io::Read, pin::pin};

use io_free::{
    buffer::ReadBuffer,
    io::Io,
    net::{Handle, NetError, NetRead, NetWrite},
    pump::{Pump, PumpState},
    vocab,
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

// The host I/O vocabulary
vocab! {
    App, AppYield, AppOutput {
        Read(NetRead),
        Write(NetWrite),
    }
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
                AppYield::Write(params) => {
                    print!("> {}", String::from_utf8_lossy(&params.bytes));
                    answer.reply(AppOutput::Write(Ok(())));
                }
                AppYield::Read(params) => {
                    let n = peer.read(answer.spare(params.handle).unwrap()).unwrap();
                    answer.filled(params.handle, n);
                }
            },
            PumpState::Complete(reply) => break reply,
        }
    };

    println!("< {}", reply.unwrap());
}
