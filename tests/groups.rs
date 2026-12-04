//! Layers over vocabularies embedding a group: the group's own `forward`
//! passes its requests down from any vocabulary embedding it.

use std::{
    future::Future,
    pin::{Pin, pin},
    time::Duration,
};

use pimalaya_coroutine::{buffer::ReadBuffer, io::Io, net::*, pump::Pump, time::*, vocab};

vocab! {
    App, AppYield, AppReply {
        Net(group pimalaya_coroutine::net_group),
        Now(TimeNow),
    }
}

vocab! {
    Bytes, BytesYield, BytesReply {
        Net(group pimalaya_coroutine::net_group),
    }
}

/// A layer over `App` answering the clock itself (a frozen one) and
/// passing the network group down with the group's own `forward`, `inner`
/// pinned by the caller.
async fn frozen<F: Future>(inner: Pin<&mut F>) -> F::Output {
    let mut pump = Pump::<App, _, _>::new(inner, ReadBuffer::new(4, 64));

    while let Some((ask, answer)) = pump.resume() {
        match ask {
            AppYield::Net(ask) => ask.forward(Io::<Bytes>::new(), answer).await,
            AppYield::Now(()) => answer.reply(AppReply::Now(Duration::from_secs(42))),
        }
    }

    pump.output()
}

#[test]
fn a_group_forwards_from_a_vocabulary_embedding_it() {
    let inner = async {
        let io = Io::<App>::new();
        let handle = io.connect(NetEndpoint::Unix("x".into())).await.unwrap();
        io.write(handle, &[b"ping\n"]).await.unwrap();
        let line = io.read_until(handle, |mut view| {
            let data = view.data();
            let end = data.iter().position(|byte| *byte == b'\n')?;
            view.consume(end + 1);
            Some(data[..end].to_vec())
        });
        let line = line.await.unwrap();
        (line, io.now().await)
    };

    let inner = pin!(inner);
    let coroutine = pin!(frozen(inner));
    let mut pump = Pump::<Bytes, _, _>::new(coroutine, ReadBuffer::new(64, 64));
    let mut written = Vec::new();

    while let Some((ask, mut answer)) = pump.resume() {
        match ask {
            BytesYield::Net(NetYield::Connect(_)) => {
                answer.reply(BytesReply::Net(NetReply::Connect(Ok(Handle(1)))));
            }
            BytesYield::Net(NetYield::Write((_, bytes))) => {
                written.extend(bytes);
                answer.reply(BytesReply::Net(NetReply::Write(Ok(()))));
            }
            BytesYield::Net(NetYield::Read((handle, _))) => {
                answer.spare(handle).unwrap()[..5].copy_from_slice(b"pong\n");
                answer.filled(handle, 5);
            }
            BytesYield::Net(_) => panic!("unexpected request"),
        }
    }

    assert_eq!(pump.output(), (b"pong".to_vec(), Duration::from_secs(42)));
    assert_eq!(written, b"ping\n");
}
