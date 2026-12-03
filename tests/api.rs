//! The public API driven end to end: every request of [`Io`], both kinds
//! of host buffers, lent or owned, and the pump's answering paths.

use std::{
    future::{Future, poll_fn},
    pin::pin,
    task::Poll,
};

use pimalaya_coroutine::{
    buffer::{HostBuffers, ReadBuffer, ReadBufferFull, ReadBuffers},
    io::Io,
    net::*,
    process::*,
    pump::Pump,
    vocab,
};

vocab! {
    App, AppYield, AppReply {
        Read(NetRead),
        Write(NetWrite),
        Connect(NetConnect),
        TlsUpgrade(NetTlsUpgrade),
        Close(NetClose),
        Exec(ProcessExec),
    }
}

/// A host answering every request of [`App`], one byte per read from
/// `incoming`, and recording what it was asked.
fn host<F: Future, B: HostBuffers>(
    coroutine: F,
    buffers: B,
    incoming: &[u8],
) -> (F::Output, Vec<String>) {
    let coroutine = pin!(coroutine);
    let mut pump = Pump::<App, _, _>::new(coroutine, buffers);
    let mut incoming = incoming.iter();
    let mut asked = Vec::new();

    while let Some((ask, answer)) = pump.step() {
        match ask {
            AppYield::Connect(endpoint) => {
                asked.push(format!("connect {endpoint:?}"));
                answer.reply(AppReply::Connect(Handle(7)));
            }
            AppYield::TlsUpgrade(handle) => {
                asked.push(format!("upgrade {}", handle.0));
                answer.reply(AppReply::TlsUpgrade(()));
            }
            AppYield::Close(handle) => {
                let mut answer = answer;
                answer.buffers().remove(handle);
                asked.push(format!("close {}", handle.0));
                answer.reply(AppReply::Close(()));
            }
            AppYield::Exec(command) => {
                asked.push(format!("exec {}", command.argv.join(" ")));
                let output = ProcessOutput {
                    status: Some(0),
                    stdout: command.stdin.clone(),
                    stderr: Vec::new(),
                };
                answer.reply(AppReply::Exec(output));
            }
            AppYield::Write((handle, pieces)) => {
                asked.push(format!("write {} {:?}", handle.0, pieces));
                answer.reply(AppReply::Write(()));
            }
            AppYield::Read(handle) => {
                asked.push(format!("read {}", handle.0));
                let mut answer = answer;
                let spare = answer.spare(handle).unwrap();
                let n = match incoming.next() {
                    Some(byte) => {
                        spare[0] = *byte;
                        1
                    }
                    None => 0,
                };
                answer.filled(handle, n);
            }
        }
    }

    (pump.output(), asked)
}

/// Reads one line, EOF ending it early.
async fn line(io: Io<App>, handle: Handle) -> (Vec<u8>, bool) {
    loop {
        let line = io
            .read(handle, |mut view| {
                let data = view.data();
                match data.iter().position(|b| *b == b'\n') {
                    Some(end) => {
                        view.consume(end + 1);
                        Some((data[..end].to_vec(), false))
                    }
                    None if view.eof() => {
                        view.consume(data.len());
                        Some((data.to_vec(), true))
                    }
                    None => None,
                }
            })
            .await;

        if let Some(line) = line {
            return line;
        }
    }
}

#[test]
fn every_request_reaches_the_host() {
    let coroutine = async {
        let io = Io::<App>::default();
        let handle = io
            .connect(NetEndpoint::Tcp {
                host: "localhost".into(),
                port: 25,
            })
            .await;
        io.tls_upgrade(handle).await;
        io.write(handle, &[b"he", b"llo"]).await;
        let first = line(io, handle).await;
        let rest = line(io, handle).await;
        io.close(handle).await;

        let argv = [String::from("cat"), String::from("-")];
        let command = ProcessCommand {
            argv: argv.to_vec(),
            stdin: b"input".to_vec(),
        };
        let output = io.exec(command).await;
        (first, rest, output)
    };

    let ((first, rest, output), asked) = host(coroutine, ReadBuffer::new(4, 64), b"ok\nbye");

    assert_eq!(first, (b"ok".to_vec(), false));
    assert_eq!(rest, (b"bye".to_vec(), true));
    assert_eq!(output.status, Some(0));
    assert_eq!(output.stdout, b"input");
    assert_eq!(asked[0], "connect Tcp { host: \"localhost\", port: 25 }");
    assert_eq!(asked[1], "upgrade 7");
    assert_eq!(asked[2], "write 7 [104, 101, 108, 108, 111]");
    assert_eq!(asked[asked.len() - 2], "close 7");
    assert_eq!(asked[asked.len() - 1], "exec cat -");
}

#[test]
#[allow(clippy::clone_on_copy)]
fn ask_takes_any_request_and_keeps_what_the_closure_returns() {
    let coroutine = async {
        let io = Io::<App>::new();
        let copy = io;
        let handle = copy
            .ask::<NetConnect, _, _>(NetEndpoint::Unix("sock".into()), |h| h)
            .await;
        io.clone()
            .ask::<NetClose, _, _>(handle, |()| "closed")
            .await
    };

    let (out, asked) = host(coroutine, ReadBuffer::new(4, 64), b"");
    assert_eq!(out, "closed");
    assert_eq!(asked, ["connect Unix(\"sock\")", "close 7"]);
}

#[test]
fn lent_buffer_outlives_the_pump() {
    let mut buffer = ReadBuffer::new(8, 64);

    let coroutine = async {
        let io = Io::<App>::new();
        io.read(Handle(0), |mut view| view.consume(1)).await;
    };

    host(coroutine, &mut buffer, b"x");
    assert!(buffer.is_empty());
}

#[test]
fn lent_buffer_keeps_unconsumed_bytes_for_the_next_pump() {
    let mut buffer = ReadBuffer::new(8, 64);

    let first = async {
        let io = Io::<App>::new();
        io.read(Handle(0), |_| ()).await;
    };
    host(first, &mut buffer, b"x");
    assert!(!buffer.is_empty());

    let second = async {
        let io = Io::<App>::new();
        io.read(Handle(0), |view| view.data().to_vec()).await
    };
    let (data, _) = host(second, &mut buffer, b"y");
    assert_eq!(data, b"xy");
}

#[test]
fn buffers_per_stream_are_lent_and_removed_by_handle() {
    let coroutine = async {
        let io = Io::<App>::new();
        let a = line(io, Handle(1)).await;
        io.close(Handle(1)).await;
        let b = line(io, Handle(1)).await;
        (a, b)
    };

    let ((a, b), _) = host(coroutine, ReadBuffers::new(2, 64), b"ab\ncd");
    assert_eq!(a, (b"ab".to_vec(), false));
    assert_eq!(b, (b"cd".to_vec(), true));
}

#[test]
fn consumed_bytes_are_compacted_before_growing() {
    let mut buffer = ReadBuffer::new(4, 4);
    let spare = buffer.spare(Handle(0)).unwrap();
    spare.copy_from_slice(b"abcd");
    buffer.filled(Handle(0), 4);

    buffer.view(Handle(0)).consume(2);
    buffer.consume(Handle(0));

    let spare = buffer.spare(Handle(0)).unwrap();
    assert_eq!(spare.len(), 2);
    spare.copy_from_slice(b"ef");
    buffer.filled(Handle(0), 2);

    assert_eq!(buffer.view(Handle(0)).data(), b"cdef");
    assert_eq!(buffer.spare(Handle(0)), Err(ReadBufferFull(4)));
}

#[test]
fn a_removed_stream_starts_over() {
    let mut buffer = ReadBuffer::new(4, 4);
    buffer.spare(Handle(0)).unwrap().copy_from_slice(b"abcd");
    buffer.filled(Handle(0), 4);

    buffer.remove(Handle(0));
    assert!(buffer.is_empty());
    assert!(!buffer.view(Handle(0)).eof());
    assert_eq!(buffer.spare(Handle(0)).unwrap().len(), 4);
}

#[test]
fn the_pump_lends_its_buffers_and_answers_directly() {
    let coroutine = async {
        let io = Io::<App>::new();
        let handle = io.connect(NetEndpoint::Unix("x".into())).await;
        let data = io.read(handle, |view| view.data().to_vec()).await;
        (handle, data)
    };

    let coroutine = pin!(coroutine);
    let mut pump = Pump::<App, _, _>::new(coroutine, ReadBuffer::new(4, 64));

    let Some(AppYield::Connect(_)) = pump.resume() else {
        panic!("expected a connect");
    };
    pump.answer(AppReply::Connect(Handle(3)));

    let Some(AppYield::Read(handle)) = pump.resume() else {
        panic!("expected a read");
    };
    pump.spare(handle).unwrap()[..2].copy_from_slice(b"hi");
    pump.filled(handle, 2);

    assert!(pump.resume().is_none());
    assert_eq!(pump.buffers().view(Handle(3)).data(), b"hi");
    assert_eq!(pump.output(), (Handle(3), b"hi".to_vec()));
}

/// The coroutine completes while its request is still in flight.
#[test]
#[should_panic(expected = "completed with a request in flight")]
fn completed_with_a_request_in_flight() {
    let mut read = pin!(Io::<App>::new().read(Handle(0), |_| ()));

    let coroutine = pin!(poll_fn(|cx| {
        let _ = read.as_mut().poll(cx);
        Poll::Ready(())
    }));

    let mut pump = Pump::<App, _, _>::new(coroutine, ReadBuffer::new(4, 4));
    while pump.resume().is_some() {}
}

#[test]
#[should_panic(expected = "coroutine still running")]
fn output_before_completion() {
    let coroutine = pin!(Io::<App>::new().read(Handle(0), |_| ()));
    let mut pump = Pump::<App, _, _>::new(coroutine, ReadBuffer::new(4, 4));
    pump.resume();
    pump.output();
}

#[test]
fn closing_a_stream_through_a_lent_buffer_forgets_its_bytes() {
    let mut buffer = ReadBuffer::new(8, 64);

    let coroutine = async {
        let io = Io::<App>::new();
        io.read(Handle(0), |_| ()).await;
        io.close(Handle(0)).await;
    };

    host(coroutine, &mut buffer, b"x");
    assert!(buffer.is_empty());
}

#[test]
fn a_large_write_is_split_in_chunks() {
    use pimalaya_coroutine::io::WRITE_CHUNK;

    let message = vec![b'x'; 2 * WRITE_CHUNK + 10];
    let coroutine = async {
        let io = Io::<App>::new();
        let (head, tail) = message.split_at(10);
        io.write(Handle(0), &[head, b"", tail]).await;
        io.write(Handle(0), &[b"", b""]).await;
    };

    let coroutine = pin!(coroutine);
    let mut pump = Pump::<App, _, _>::new(coroutine, ReadBuffer::new(4, 4));
    let mut chunks = Vec::new();

    while let Some((ask, answer)) = pump.step() {
        let AppYield::Write((_, bytes)) = ask else {
            panic!("expected a write");
        };
        chunks.push(bytes.len());
        answer.reply(AppReply::Write(()));
    }

    assert_eq!(chunks, [WRITE_CHUNK, WRITE_CHUNK, 10]);
}
