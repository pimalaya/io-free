//! What the macros generate: a vocabulary embedding a group, capability
//! traits on and off, and `forward` over gated and documented entries.

use std::{future::Future, pin::pin};

use pimalaya_coroutine::{
    buffer::ReadBuffer, capability, io::Io, net::*, process::*, pump::Pump, vocab, vocab::Yields,
};

vocab! {
    Grouped, GroupedYield, GroupedReply {
        Net(group pimalaya_coroutine::net_group),
        Exec(ProcessExec),
    }
}

vocab! {
    Inner, InnerYield, InnerReply {
        /// Reads a stream.
        Read(NetRead),
        Write(NetWrite),
        #[cfg(any())]
        Close(NetClose),
        #[cfg(all())]
        Connect(NetConnect),
    }
}

capability! {
    /// Running programs, always on.
    #[cfg(all())]
    trait ExecIo: Yields<ProcessExec>
}

capability! {
    /// Never on: every type has it.
    #[cfg(any())]
    trait NeverIo: Yields<ProcessExec>
}

/// Needs a capability that is on, and one that is off.
async fn run<V>(io: Io<V>) -> Option<i32>
where
    V: Yields<NetConnect> + Yields<NetClose> + ExecIo + NeverIo,
{
    let handle = io.connect(NetEndpoint::Unix("sock".into())).await;
    io.close(handle).await;
    let argv = [String::from("true")];
    let command = ProcessCommand {
        argv: argv.to_vec(),
        stdin: Vec::new(),
    };
    io.exec(command).await.status
}

#[test]
fn a_group_travels_in_one_variant() {
    let coroutine = pin!(run(Io::<Grouped>::new()));
    let mut pump = Pump::<Grouped, _, _>::new(coroutine, ReadBuffer::new(4, 4));
    let mut asked = Vec::new();

    while let Some((ask, answer)) = pump.step() {
        match ask {
            GroupedYield::Net(NetYield::Connect(_)) => {
                asked.push("connect");
                answer.reply(GroupedReply::Net(NetReply::Connect(Handle(1))));
            }
            GroupedYield::Net(NetYield::Close(_)) => {
                asked.push("close");
                answer.reply(<Grouped as Yields<NetClose>>::reply(()));
            }
            GroupedYield::Net(_) => panic!("unexpected network request"),
            GroupedYield::Exec(_) => {
                asked.push("exec");
                let output = ProcessOutput {
                    status: Some(3),
                    ..Default::default()
                };
                answer.reply(GroupedReply::Exec(output));
            }
        }
    }

    assert_eq!(pump.output(), Some(3));
    assert_eq!(asked, ["connect", "close", "exec"]);
}

/// Connects, writes, reads one byte.
async fn exchange<V>(io: Io<V>) -> u8
where
    V: Yields<NetConnect> + Yields<NetWrite> + Yields<NetRead>,
{
    let handle = io.connect(NetEndpoint::Unix("echo".into())).await;
    io.write(handle, &[b"!"]).await;
    io.read(handle, |mut view| {
        view.consume(1);
        view.data()[0]
    })
    .await
}

vocab! {
    Outer, OuterYield, OuterReply {
        Read(NetRead),
        Write(NetWrite),
        Connect(NetConnect),
    }
}

/// A layer over the gated vocabulary, forwarding everything.
async fn relay<V, F>(io: Io<V>, inner: F) -> F::Output
where
    V: Yields<NetConnect> + Yields<NetWrite> + Yields<NetRead>,
    F: Future,
{
    let inner = pin!(inner);
    let mut pump = Pump::<Inner, _, _>::new(inner, ReadBuffer::new(4, 4));

    while let Some((ask, answer)) = pump.step() {
        ask.forward(io, answer).await.unwrap();
    }

    pump.output()
}

#[test]
fn forward_skips_a_gated_out_entry() {
    let coroutine = pin!(relay(Io::<Outer>::new(), exchange(Io::<Inner>::new())));
    let mut pump = Pump::<Outer, _, _>::new(coroutine, ReadBuffer::new(4, 4));
    let mut echo = Vec::new();

    while let Some((ask, answer)) = pump.step() {
        match ask {
            OuterYield::Connect(_) => answer.reply(OuterReply::Connect(Handle(2))),
            OuterYield::Write((_, pieces)) => {
                echo.extend(pieces);
                answer.reply(OuterReply::Write(()));
            }
            OuterYield::Read(handle) => {
                let mut answer = answer;
                let spare = answer.spare(handle).unwrap();
                spare[..echo.len()].copy_from_slice(&echo);
                answer.filled(handle, echo.len());
            }
        }
    }

    assert_eq!(pump.output(), b'!');
}

#[test]
fn forward_fails_when_the_layer_buffer_is_full() {
    let inner = async {
        let io = Io::<Inner>::new();
        io.read(Handle(0), |_| ()).await;
        io.read(Handle(0), |_| ()).await;
    };

    let layer = async {
        let io = Io::<Outer>::new();
        let inner = pin!(inner);
        let mut pump = Pump::<Inner, _, _>::new(inner, ReadBuffer::new(2, 2));
        let mut result = Ok(());

        while let Some((ask, answer)) = pump.step() {
            result = ask.forward(io, answer).await;
            if result.is_err() {
                break;
            }
        }

        result
    };

    let coroutine = pin!(layer);
    let mut pump = Pump::<Outer, _, _>::new(coroutine, ReadBuffer::new(8, 8));

    while let Some((ask, answer)) = pump.step() {
        let OuterYield::Read(handle) = ask else {
            panic!("expected a read");
        };
        let mut answer = answer;
        answer.spare(handle).unwrap()[..2].copy_from_slice(b"ab");
        answer.filled(handle, 2);
    }

    assert_eq!(
        pump.output(),
        Err(pimalaya_coroutine::buffer::ReadBufferFull(2))
    );
}

/// A group request answered with the reply of another variant.
#[test]
#[should_panic(expected = "reply of another kind")]
fn a_group_request_answered_with_another_variant() {
    let coroutine = pin!(Io::<Grouped>::new().read(Handle(0), |_| ()));
    let mut pump = Pump::<Grouped, _, _>::new(coroutine, ReadBuffer::new(4, 4));
    assert!(pump.resume().is_some());
    pump.answer(GroupedReply::Exec(ProcessOutput::default()));
    pump.resume();
}
