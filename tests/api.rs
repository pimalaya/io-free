//! # Public API
//!
//! The public API driven end to end: every request of [`Io`], every kind
//! of host buffers, lent or owned, and the pump's answering paths.

use std::{
    cell::Cell,
    error::Error,
    future::{Future, poll_fn},
    io,
    pin::pin,
    task::Poll,
    time::Duration,
};

use io_free::{
    buffer::{HostBuffers, ReadBuffer, ReadBufferFull, ReadBufferNone, ReadBuffers},
    io::Io,
    net::{connect::*, tls::*, *},
    process::*,
    pump::{Pump, PumpState},
    time::*,
    vocab,
};

vocab! {
    App, AppYield, AppOutput {
        Read(NetRead),
        Write(NetWrite),
        Connect(NetConnect),
        TlsUpgrade(NetTlsUpgrade),
        Close(NetClose),
        Exec(ProcessExec),
        Now(TimeNow),
        Sleep(TimeSleep),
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

    let output = loop {
        match pump.resume() {
            PumpState::Yielded {
                request: ask,
                answer,
            } => match ask {
                AppYield::Connect(NetConnectTo { endpoint, .. }) => {
                    asked.push(format!("connect {endpoint:?}"));
                    answer.reply(AppOutput::Connect(Ok(Handle(7))));
                }
                AppYield::TlsUpgrade(params) => {
                    let handle = params.handle.0;
                    asked.push(format!(
                        "upgrade {handle} {} {:?}",
                        params.host, params.alpn
                    ));
                    answer.reply(AppOutput::TlsUpgrade(Ok(())));
                }
                AppYield::Close(handle) => {
                    let mut answer = answer;
                    answer.buffers().remove(handle);
                    asked.push(format!("close {}", handle.0));
                    answer.reply(AppOutput::Close(Ok(())));
                }
                AppYield::Exec(command) => {
                    asked.push(format!("exec {}", command.argv.join(" ")));
                    let output = ProcessOutput {
                        status: Some(0),
                        stdout: command.stdin.clone(),
                        stderr: Vec::new(),
                    };
                    answer.reply(AppOutput::Exec(output));
                }
                AppYield::Now(()) => {
                    asked.push(String::from("now"));
                    answer.reply(AppOutput::Now(Duration::from_secs(asked.len() as u64)));
                }
                AppYield::Sleep(duration) => {
                    asked.push(format!("sleep {}", duration.as_secs()));
                    answer.reply(AppOutput::Sleep(Ok(())));
                }
                AppYield::Write(params) => {
                    asked.push(format!("write {} {:?}", params.handle.0, params.bytes));
                    answer.reply(AppOutput::Write(Ok(())));
                }
                AppYield::Read(params) => {
                    match params.timeout {
                        Some(timeout) => {
                            asked.push(format!("read {} {timeout:?}", params.handle.0))
                        }
                        None => asked.push(format!("read {}", params.handle.0)),
                    }

                    let mut answer = answer;
                    let spare = answer.spare(params.handle).unwrap();
                    let n = match incoming.next() {
                        Some(byte) => {
                            spare[0] = *byte;
                            1
                        }
                        None => 0,
                    };
                    answer.filled(params.handle, n);
                }
            },
            PumpState::Complete(output) => break output,
        }
    };

    (output, asked)
}

/// Reads one line, EOF ending it early.
async fn line(io: Io<App>, handle: Handle) -> (Vec<u8>, bool) {
    let line = io.read_until(handle, |mut view| {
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
    });

    line.await.unwrap()
}

#[test]
fn every_request_reaches_the_host() {
    let coroutine = async {
        let io = Io::<App>::default();
        let endpoint = NetEndpoint::Tcp {
            host: "localhost".into(),
            port: 25,
        };
        let handle = io.connect(endpoint, NetProfile::default()).await.unwrap();
        let alpn = vec![String::from("smtp")];
        io.tls_upgrade(handle, "localhost".into(), alpn)
            .await
            .unwrap();
        io.write(handle, &[b"he", b"llo"]).await.unwrap();
        let first = line(io, handle).await;
        let rest = line(io, handle).await;
        io.close(handle).await.unwrap();

        let argv = [String::from("cat"), String::from("-")];
        let command = ProcessCommand {
            argv: argv.to_vec(),
            stdin: b"input".to_vec(),
        };
        let output = io.exec(command).await;
        let start = io.now().await;
        io.sleep(Duration::from_secs(29)).await.unwrap();
        let end = io.now().await;
        (first, rest, output, end - start)
    };

    let ((first, rest, output, elapsed), asked) =
        host(coroutine, ReadBuffer::new(4, 64), b"ok\nbye");

    assert_eq!(first, (b"ok".to_vec(), false));
    assert_eq!(rest, (b"bye".to_vec(), true));
    assert_eq!(output.status, Some(0));
    assert_eq!(output.stdout, b"input");
    assert_eq!(elapsed, Duration::from_secs(2));
    assert_eq!(asked[0], "connect Tcp { host: \"localhost\", port: 25 }");
    assert_eq!(asked[1], "upgrade 7 localhost [\"smtp\"]");
    assert_eq!(asked[2], "write 7 [104, 101, 108, 108, 111]");
    assert_eq!(asked[asked.len() - 5], "close 7");
    assert_eq!(asked[asked.len() - 4], "exec cat -");
    assert_eq!(asked[asked.len() - 2], "sleep 29");
}

#[test]
#[allow(clippy::clone_on_copy)]
fn ask_takes_any_request_and_keeps_what_the_closure_returns() {
    let coroutine = async {
        let io = Io::<App>::new();
        let copy = io;
        let handle = copy
            .r#yield::<NetConnect, _, _>(
                NetConnectTo {
                    endpoint: NetEndpoint::Unix("sock".into()),
                    profile: NetProfile::default(),
                },
                |h| h.unwrap(),
            )
            .await;
        io.clone()
            .r#yield::<NetClose, _, _>(handle, |r| r.map(|()| "closed"))
            .await
    };

    let (out, asked) = host(coroutine, ReadBuffer::new(4, 64), b"");
    assert_eq!(out.unwrap(), "closed");
    assert_eq!(asked, ["connect Unix(\"sock\")", "close 7"]);
}

#[test]
fn a_read_timeout_reaches_the_host() {
    let coroutine = async {
        let io = Io::<App>::new();
        let timeout = Duration::from_millis(5);
        io.read_timeout(Handle(0), timeout, |view| view.data().to_vec())
            .await
    };

    let (data, asked) = host(coroutine, ReadBuffer::new(4, 64), b"x");
    assert_eq!(data.unwrap(), b"x");
    assert_eq!(asked, ["read 0 5ms"]);
}

#[test]
fn read_until_fails_at_eof() {
    let coroutine = async {
        let io = Io::<App>::new();
        io.read_until(Handle(0), |view| view.data().ends_with(b"\n").then_some(()))
            .await
    };

    let (out, asked) = host(coroutine, ReadBuffer::new(4, 64), b"ab");
    assert!(matches!(out, Err(NetError::Eof)));
    assert_eq!(asked.len(), 3);
}

#[test]
fn lent_buffer_outlives_the_pump() {
    let mut buffer = ReadBuffer::new(8, 64);

    let coroutine = async {
        let io = Io::<App>::new();
        io.read(Handle(0), |mut view| view.consume(1))
            .await
            .unwrap();
    };

    host(coroutine, &mut buffer, b"x");
    assert!(buffer.is_empty());
}

#[test]
fn lent_buffer_keeps_unconsumed_bytes_for_the_next_pump() {
    let mut buffer = ReadBuffer::new(8, 64);

    let first = async {
        let io = Io::<App>::new();
        io.read(Handle(0), |_| ()).await.unwrap();
    };
    host(first, &mut buffer, b"x");
    assert!(!buffer.is_empty());

    let second = async {
        let io = Io::<App>::new();
        io.read(Handle(0), |view| view.data().to_vec()).await
    };
    let (data, _) = host(second, &mut buffer, b"y");
    assert_eq!(data.unwrap(), b"xy");
}

#[test]
fn buffers_per_stream_are_lent_and_removed_by_handle() {
    let coroutine = async {
        let io = Io::<App>::new();
        let a = line(io, Handle(1)).await;
        io.close(Handle(1)).await.unwrap();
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
fn consuming_past_the_end_saturates() {
    let mut buffer = ReadBuffer::new(4, 4);
    buffer.spare(Handle(0)).unwrap()[..2].copy_from_slice(b"ab");
    buffer.filled(Handle(0), 2);

    let mut view = buffer.view(Handle(0));
    view.consume(1);
    view.consume(usize::MAX);
    buffer.consume(Handle(0));

    assert!(buffer.view(Handle(0)).data().is_empty());
}

/// A view shows what is left to consume, so one closure takes messages one
/// after the other without an offset of its own.
#[test]
fn consuming_advances_the_view() {
    let mut buffer = ReadBuffer::new(8, 8);
    buffer.spare(Handle(0)).unwrap()[..6].copy_from_slice(b"a\nbc\nd");
    buffer.filled(Handle(0), 6);

    let mut view = buffer.view(Handle(0));
    view.consume(2);
    assert_eq!(view.data(), b"bc\nd");
    view.consume(3);
    assert_eq!(view.data(), b"d");
    buffer.consume(Handle(0));

    assert_eq!(buffer.view(Handle(0)).data(), b"d");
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
        let handle = io
            .connect(NetEndpoint::Unix("x".into()), NetProfile::default())
            .await
            .unwrap();
        let data = io.read(handle, |view| view.data().to_vec()).await;
        (handle, data.unwrap())
    };

    let coroutine = pin!(coroutine);
    let mut pump = Pump::<App, _, _>::new(coroutine, ReadBuffer::new(4, 64));

    let PumpState::Yielded {
        request: AppYield::Connect(_),
        answer,
    } = pump.resume()
    else {
        panic!("expected a connect");
    };
    answer.reply(AppOutput::Connect(Ok(Handle(3))));

    let PumpState::Yielded {
        request: AppYield::Read(params),
        mut answer,
    } = pump.resume()
    else {
        panic!("expected a read");
    };
    assert_eq!(params.timeout, None);
    answer.spare(params.handle).unwrap()[..2].copy_from_slice(b"hi");
    answer.filled(params.handle, 2);

    let PumpState::Complete(output) = pump.resume() else {
        panic!("coroutine still running");
    };
    assert_eq!(pump.buffers().view(Handle(3)).data(), b"hi");
    assert_eq!(output, (Handle(3), b"hi".to_vec()));
}

/// The host's own error survives whole: its message through the chain,
/// its type by downcast.
#[test]
fn a_failed_read_keeps_the_host_error_whole() {
    let coroutine = pin!(Io::<App>::new().read(Handle(0), |_| ()));
    let mut pump = Pump::<App, _, _>::new(coroutine, ReadBuffer::new(4, 4));

    let PumpState::Yielded {
        request: AppYield::Read(_),
        answer,
    } = pump.resume()
    else {
        panic!("expected a read");
    };
    let reset = io::Error::new(io::ErrorKind::ConnectionReset, "peer reset");
    answer.fail::<NetRead>(NetError::failed(reset));
    let PumpState::Complete(output) = pump.resume() else {
        panic!("coroutine still running");
    };

    let err = output.unwrap_err();
    assert_eq!(err.to_string(), "Network request failed");

    let source = err.clone().source().map(ToString::to_string);
    assert_eq!(source.as_deref(), Some("peer reset"));

    let host = err.source().and_then(|err| err.downcast_ref::<io::Error>());
    assert_eq!(
        host.map(io::Error::kind),
        Some(io::ErrorKind::ConnectionReset)
    );
}

/// An interrupted read consumed nothing: the protocol goes on.
#[test]
fn an_interrupted_read_consumes_nothing() {
    let coroutine = async {
        let io = Io::<App>::new();
        io.read(Handle(0), |_| ()).await.unwrap();
        let interrupted = io.read(Handle(0), |mut view| view.consume(2)).await;
        let data = io.read(Handle(0), |view| view.data().to_vec()).await;
        (interrupted, data.unwrap())
    };

    let coroutine = pin!(coroutine);
    let mut pump = Pump::<App, _, _>::new(coroutine, ReadBuffer::new(4, 4));

    let PumpState::Yielded {
        request: _,
        mut answer,
    } = pump.resume()
    else {
        panic!("a read");
    };
    answer.spare(Handle(0)).unwrap()[..2].copy_from_slice(b"ab");
    answer.filled(Handle(0), 2);

    let PumpState::Yielded { request: _, answer } = pump.resume() else {
        panic!("a read");
    };
    answer.fail::<NetRead>(NetError::Interrupted);

    let PumpState::Yielded {
        request: _,
        mut answer,
    } = pump.resume()
    else {
        panic!("a read");
    };
    answer.spare(Handle(0)).unwrap()[..1].copy_from_slice(b"c");
    answer.filled(Handle(0), 1);
    let PumpState::Complete(output) = pump.resume() else {
        panic!("coroutine still running");
    };

    let (interrupted, data) = output;
    let err = interrupted.unwrap_err();
    assert!(matches!(err, NetError::Interrupted));
    assert_eq!(err.to_string(), "Network request interrupted by the host");
    assert!(err.source().is_none());
    assert_eq!(data, b"abc");
}

/// A full buffer fails the read, not the host.
#[test]
fn a_full_buffer_fails_the_read() {
    let coroutine = Io::<App>::new().read_until(Handle(0), |_| None::<()>);
    let coroutine = pin!(coroutine);
    let mut pump = Pump::<App, _, _>::new(coroutine, ReadBuffer::new(2, 2));

    let output = loop {
        match pump.resume() {
            PumpState::Yielded {
                request: AppYield::Read(params),
                mut answer,
            } => match answer.spare(params.handle) {
                Ok(spare) => {
                    spare[0] = b'x';
                    answer.filled(params.handle, 1);
                }
                Err(err) => answer.fail::<NetRead>(err.into()),
            },
            PumpState::Yielded { .. } => panic!("a request other than a read"),
            PumpState::Complete(output) => break output,
        }
    };

    let err = output.unwrap_err();
    assert!(matches!(err, NetError::BufferFull(ReadBufferFull(2))));
    assert_eq!(err.to_string(), "Network read buffer full");

    let source = err.source().map(ToString::to_string);
    assert_eq!(source.as_deref(), Some("Read buffer full at 2 bytes"));
}

#[test]
fn other_errors_display_without_source() {
    let timed_out = NetError::TimedOut;
    assert_eq!(timed_out.to_string(), "Network request timed out");
    assert!(timed_out.source().is_none());

    let eof = NetError::Eof;
    assert_eq!(eof.to_string(), "Stream ended before the read completed");
    assert!(eof.source().is_none());
}

/// A failed chunk stops the write, whichever it is, a full one or the last
/// short one: its error is the write's, the next chunk is never asked.
#[test]
fn a_failed_write_stops_at_its_chunk() {
    use io_free::io::WRITE_CHUNK;

    let message = vec![b'x'; 2 * WRITE_CHUNK + 10];
    let pieces: [&[u8]; 1] = [&message];
    let sizes = [WRITE_CHUNK, WRITE_CHUNK, 10];

    for failing in 0..sizes.len() {
        let coroutine = pin!(Io::<App>::new().write(Handle(0), &pieces));
        let mut pump = Pump::<App, _, _>::new(coroutine, ReadBuffer::new(4, 4));
        let mut asked = Vec::new();

        let output = loop {
            match pump.resume() {
                PumpState::Yielded {
                    request: ask,
                    answer,
                } => {
                    let AppYield::Write(params) = ask else {
                        panic!("expected a write");
                    };
                    asked.push(params.bytes.len());

                    if asked.len() == failing + 1 {
                        answer.fail::<NetWrite>(NetError::Interrupted);
                    } else {
                        answer.reply(AppOutput::Write(Ok(())));
                    }
                }
                PumpState::Complete(output) => break output,
            }
        };

        assert_eq!(asked, sizes[..=failing]);
        assert!(matches!(output, Err(NetError::Interrupted)));
    }
}

#[test]
fn a_refused_connect_and_an_interrupted_sleep_reach_the_coroutine() {
    let coroutine = async {
        let io = Io::<App>::new();
        let connect = io
            .connect(NetEndpoint::Unix("x".into()), NetProfile::default())
            .await;
        let upgrade = io.tls_upgrade(Handle(0), "x".into(), Vec::new()).await;
        let close = io.close(Handle(0)).await;
        let sleep = io.sleep(Duration::from_secs(1)).await;
        (connect, upgrade, close, sleep)
    };

    let coroutine = pin!(coroutine);
    let mut pump = Pump::<App, _, _>::new(coroutine, ReadBuffer::new(4, 4));

    let output = loop {
        match pump.resume() {
            PumpState::Yielded {
                request: ask,
                answer,
            } => match ask {
                AppYield::Connect(_) => answer.fail::<NetConnect>(NetError::TimedOut),
                AppYield::TlsUpgrade(_) => answer.fail::<NetTlsUpgrade>(NetError::TimedOut),
                AppYield::Close(_) => answer.fail::<NetClose>(NetError::TimedOut),
                AppYield::Sleep(_) => answer.reply(AppOutput::Sleep(Err(TimeInterrupted))),
                _ => panic!("unexpected request"),
            },
            PumpState::Complete(output) => break output,
        }
    };

    let (connect, upgrade, close, sleep) = output;
    assert!(matches!(connect, Err(NetError::TimedOut)));
    assert!(matches!(upgrade, Err(NetError::TimedOut)));
    assert!(matches!(close, Err(NetError::TimedOut)));

    let err = sleep.unwrap_err();
    assert_eq!(err.to_string(), "Sleep interrupted by the host");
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
    while let PumpState::Yielded { .. } = pump.resume() {}
}

#[test]
#[should_panic(expected = "resumed after completion")]
fn resume_after_completion() {
    let coroutine = pin!(async {});
    let mut pump = Pump::<App, _, _>::new(coroutine, ReadBuffer::new(4, 4));
    assert!(matches!(pump.resume(), PumpState::Complete(())));
    let _ = pump.resume();
}

#[test]
fn closing_a_stream_through_a_lent_buffer_forgets_its_bytes() {
    let mut buffer = ReadBuffer::new(8, 64);

    let coroutine = async {
        let io = Io::<App>::new();
        io.read(Handle(0), |_| ()).await.unwrap();
        io.close(Handle(0)).await.unwrap();
    };

    host(coroutine, &mut buffer, b"x");
    assert!(buffer.is_empty());
}

#[test]
fn a_large_write_is_split_in_chunks() {
    use io_free::io::WRITE_CHUNK;

    let message = vec![b'x'; 2 * WRITE_CHUNK + 10];
    let coroutine = async {
        let io = Io::<App>::new();
        let (head, tail) = message.split_at(10);
        io.write(Handle(0), &[head, b"", tail]).await.unwrap();
        io.write(Handle(0), &[b"", b""]).await.unwrap();
    };

    let coroutine = pin!(coroutine);
    let mut pump = Pump::<App, _, _>::new(coroutine, ReadBuffer::new(4, 4));
    let mut chunks = Vec::new();

    while let PumpState::Yielded {
        request: ask,
        answer,
    } = pump.resume()
    {
        let AppYield::Write(params) = ask else {
            panic!("expected a write");
        };
        chunks.push(params.bytes.len());
        answer.reply(AppOutput::Write(Ok(())));
    }

    assert_eq!(chunks, [WRITE_CHUNK, WRITE_CHUNK, 10]);
}

/// A reply an earlier read brought completes without a read: the host
/// receives no request.
#[test]
fn read_until_completes_on_buffered_bytes_without_a_read() {
    let mut buffer = ReadBuffer::new(8, 64);
    buffer.spare(Handle(0)).unwrap()[..6].copy_from_slice(b"a\nbc\nd");
    buffer.filled(Handle(0), 6);

    let coroutine = async {
        let io = Io::<App>::new();
        let first = line(io, Handle(0)).await;
        let second = line(io, Handle(0)).await;
        (first, second)
    };

    let ((first, second), asked) = host(coroutine, &mut buffer, b"");
    assert_eq!(first, (b"a".to_vec(), false));
    assert_eq!(second, (b"bc".to_vec(), false));
    assert!(asked.is_empty(), "asked {asked:?}");
    assert_eq!(buffer.view(Handle(0)).data(), b"d");
}

/// A peek lends what is unread, read or not, and asks the host nothing.
#[test]
fn peek_lends_without_reading() {
    let mut buffer = ReadBuffer::new(8, 64);

    let coroutine = async {
        let io = Io::<App>::new();
        let empty = io.peek(Handle(0), |view| view.data().is_empty()).await;
        io.read(Handle(0), |_| ()).await.unwrap();
        let unread = io.peek(Handle(0), |mut view| {
            let data = view.data().to_vec();
            view.consume(1);
            data
        });
        (empty, unread.await)
    };

    let ((empty, unread), asked) = host(coroutine, &mut buffer, b"x");
    assert!(empty);
    assert_eq!(unread, b"x");
    assert_eq!(asked, ["read 0"]);
    assert!(buffer.is_empty());
}

/// A stream that already ended fails `read_until` without a read.
#[test]
fn read_until_on_an_ended_stream_fails_without_a_read() {
    let mut buffer = ReadBuffer::new(8, 64);
    buffer.spare(Handle(0)).unwrap();
    buffer.filled(Handle(0), 0);

    let coroutine = Io::<App>::new().read_until(Handle(0), |_| None::<()>);
    let (out, asked) = host(coroutine, &mut buffer, b"");

    assert!(matches!(out, Err(NetError::Eof)));
    assert!(asked.is_empty(), "asked {asked:?}");
}

/// With nothing unread, `read_until` hands its read to the host at the first
/// resume: the coroutine is polled once per request, never once more to look
/// at an empty buffer.
#[test]
fn read_until_on_an_empty_buffer_reads_at_once() {
    let polls = Cell::new(0);
    let mut until =
        pin!(Io::<App>::new().read_until(Handle(0), |view| { view.data().first().copied() }));
    let coroutine = poll_fn(|cx| {
        polls.set(polls.get() + 1);
        until.as_mut().poll(cx)
    });

    let (out, asked) = host(coroutine, ReadBuffer::new(8, 64), b"x");

    assert_eq!(out.unwrap(), b'x');
    assert_eq!(asked, ["read 0"]);
    assert_eq!(polls.get(), 2);
}

vocab! {
    Local, LocalYield, LocalOutput {
        Exec(ProcessExec),
        Now(TimeNow),
    }
}

/// A vocabulary with no read request runs over no buffer at all.
#[test]
fn a_vocabulary_without_reads_runs_over_no_buffer() {
    let coroutine = async {
        let io = Io::<Local>::new();
        let now = io.now().await;
        let command = ProcessCommand {
            argv: vec!["cat".into()],
            stdin: b"hi".to_vec(),
        };
        (now, io.exec(command).await.stdout)
    };

    let coroutine = pin!(coroutine);
    let mut pump = Pump::<Local, _, _>::new(coroutine, ReadBufferNone::default());

    let output = loop {
        match pump.resume() {
            PumpState::Yielded { request, answer } => match request {
                LocalYield::Now(()) => answer.reply(LocalOutput::Now(Duration::from_secs(3))),
                LocalYield::Exec(command) => {
                    let output = ProcessOutput {
                        status: Some(0),
                        stdout: command.stdin,
                        stderr: Vec::new(),
                    };
                    answer.reply(LocalOutput::Exec(output));
                }
            },
            PumpState::Complete(output) => break output,
        }
    };

    assert_eq!(output, (Duration::from_secs(3), b"hi".to_vec()));
}

/// A peek over no buffer sees no byte, on a stream that did not end.
#[test]
fn a_peek_over_no_buffer_sees_an_empty_view() {
    let peek = Io::<Local>::new().peek(Handle(0), |view| (view.data().to_vec(), view.eof()));

    let coroutine = pin!(peek);
    let mut pump = Pump::<Local, _, _>::new(coroutine, ReadBufferNone::default());

    let PumpState::Complete(output) = pump.resume() else {
        panic!("a peek reached the host");
    };
    assert_eq!(output, (Vec::new(), false));
}

/// A vocabulary that reads, run over no buffer by mistake, fails its read:
/// the host finds no room for a single byte.
#[test]
fn a_read_over_no_buffer_fails_as_a_full_buffer() {
    let coroutine = Io::<App>::new().read_until(Handle(0), |_| None::<()>);
    let coroutine = pin!(coroutine);
    let mut pump = Pump::<App, _, _>::new(coroutine, ReadBufferNone::default());

    let PumpState::Yielded {
        request: AppYield::Read(params),
        mut answer,
    } = pump.resume()
    else {
        panic!("expected a read");
    };
    assert_eq!(params.timeout, None);
    let err = answer
        .spare(params.handle)
        .map(|spare| spare.len())
        .unwrap_err();
    assert_eq!(err, ReadBufferFull(0));
    answer.fail::<NetRead>(err.into());

    let PumpState::Complete(output) = pump.resume() else {
        panic!("coroutine still running");
    };
    assert!(matches!(
        output,
        Err(NetError::BufferFull(ReadBufferFull(0)))
    ));
}

/// A host answering such a read with the end of the stream, asking for no
/// space first, ends it: the read is not asked again for ever.
#[test]
fn an_end_of_stream_over_no_buffer_ends_the_read() {
    let coroutine = Io::<App>::new().read_until(Handle(0), |_| None::<()>);
    let coroutine = pin!(coroutine);
    let mut pump = Pump::<App, _, _>::new(coroutine, ReadBufferNone::default());

    let PumpState::Yielded {
        request: AppYield::Read(params),
        answer,
    } = pump.resume()
    else {
        panic!("expected a read");
    };
    assert_eq!(params.timeout, None);
    answer.filled(params.handle, 0);

    let PumpState::Complete(output) = pump.resume() else {
        panic!("the read was asked again");
    };
    assert!(matches!(output, Err(NetError::Eof)));
}
