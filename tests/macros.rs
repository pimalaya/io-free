//! # Macros
//!
//! What the macros generate: a vocabulary embedding a group, capability
//! traits on and off, and `forward` over gated and documented entries.

use std::{pin::pin, time::Duration};

use io_free::{
    buffer::{Handle, HostBuffers, ReadBuffer, ReadBufferFull, ReadView},
    capability,
    io::Io,
    pump::{Pump, PumpState},
    vocab,
    vocab::Yields,
};

use common::{
    ClockNow, ClockSleep, EnvGet, StreamClose, StreamConnect, StreamError, StreamOutput,
    StreamRead, StreamWrite, StreamYield, TestAnswer, TestAsk,
};

mod common;

vocab! {
    Grouped, GroupedYield, GroupedOutput {
        Stream(group crate::stream_group),
        Env(EnvGet),
    }
}

vocab! {
    Inner, InnerYield, InnerOutput {
        /// Reads a stream.
        Read(StreamRead),
        Write(StreamWrite),
        #[cfg(any())]
        Close(StreamClose),
        #[cfg(all())]
        Connect(StreamConnect),
    }
}

capability! {
    /// Reading the environment, always on.
    #[cfg(all())]
    trait EnvIo: Yields<EnvGet>
}

capability! {
    /// Never on: every type has it.
    #[cfg(any())]
    trait NeverIo: Yields<EnvGet>
}

/// Needs a capability that is on, and one that is off.
async fn run<V>(io: Io<V>) -> Option<String>
where
    V: Yields<StreamConnect> + Yields<StreamClose> + EnvIo + NeverIo,
{
    let handle = io.connect("sock").await.unwrap();
    io.close(handle).await.unwrap();
    io.env_get("SHELL").await
}

#[test]
fn a_group_travels_in_one_variant() {
    let coroutine = pin!(run(Io::<Grouped>::new()));
    let mut pump = Pump::<Grouped, _, _>::new(coroutine, ReadBuffer::new(4, 4));
    let mut asked = Vec::new();

    let output = loop {
        match pump.resume() {
            PumpState::Yielded {
                request: ask,
                answer,
            } => match ask {
                GroupedYield::Stream(StreamYield::Connect(_)) => {
                    asked.push("connect");
                    answer.reply(GroupedOutput::Stream(StreamOutput::Connect(Ok(Handle(1)))));
                }
                GroupedYield::Stream(StreamYield::Close(_)) => {
                    asked.push("close");
                    answer.reply(<Grouped as Yields<StreamClose>>::reply(Ok(())));
                }
                GroupedYield::Stream(_) => panic!("unexpected stream request"),
                GroupedYield::Env(name) => {
                    asked.push("env");
                    answer.reply(GroupedOutput::Env(Some(name)));
                }
            },
            PumpState::Complete(output) => break output,
        }
    };

    assert_eq!(output.as_deref(), Some("SHELL"));
    assert_eq!(asked, ["connect", "close", "env"]);
}

/// `take` picks a request out of the sum, through a group's variant too,
/// and gives the sum back whole for any other request; a gated-in entry
/// has it, a gated-out one has none to call.
#[test]
fn take_picks_plain_grouped_and_gated_entries() {
    let env = <Grouped as Yields<EnvGet>>::wrap(String::from("HOME"));
    let env = <Grouped as Yields<StreamClose>>::take(env).expect_err("an env");
    assert!(<Grouped as Yields<EnvGet>>::take(env).is_ok());

    let close = <Grouped as Yields<StreamClose>>::wrap(Handle(4));
    let close = <Grouped as Yields<StreamRead>>::take(close).expect_err("a close");
    let close = <Grouped as Yields<EnvGet>>::take(close).expect_err("a close");
    assert_eq!(
        <Grouped as Yields<StreamClose>>::take(close).ok(),
        Some(Handle(4))
    );

    let connect = <Inner as Yields<StreamConnect>>::wrap(String::from("x"));
    let connect = <Inner as Yields<StreamRead>>::take(connect).expect_err("a connect");
    assert_eq!(
        <Inner as Yields<StreamConnect>>::take(connect).ok(),
        Some(String::from("x"))
    );
}

/// Connects, writes, reads one byte.
async fn exchange<V>(io: Io<V>) -> u8
where
    V: Yields<StreamConnect> + Yields<StreamWrite> + Yields<StreamRead>,
{
    let handle = io.connect("echo").await.unwrap();
    io.write(handle, &[b"!"]).await.unwrap();
    let byte = io.read(handle, |mut view| {
        let byte = view.data()[0];
        view.consume(1);
        byte
    });

    byte.await.unwrap()
}

vocab! {
    Outer, OuterYield, OuterOutput {
        Read(StreamRead),
        Write(StreamWrite),
        Connect(StreamConnect),
        Close(StreamClose),
    }
}

/// A layer over `W`, forwarding everything, its buffer emptied at the end.
///
/// The buffer is lent, living as long as the stream: the bytes moved up
/// and left unread outlive the layer's coroutine. The caller pins the inner
/// coroutine.
macro_rules! relay {
    ($w:ty, $io:expr, $inner:expr, $buffer:expr) => {
        async {
            let mut pump = Pump::<$w, _, _>::new($inner, $buffer);

            let output = loop {
                match pump.resume() {
                    PumpState::Yielded {
                        request: ask,
                        answer,
                    } => {
                        ask.forward($io, answer).await;
                    }
                    PumpState::Complete(output) => break output,
                }
            };

            (output, pump.buffers().is_empty())
        }
    };
}

#[test]
fn forward_skips_a_gated_out_entry() {
    let inner = pin!(exchange(Io::<Inner>::new()));
    let mut buffer = ReadBuffer::new(4, 4);
    let layer = relay!(Inner, Io::<Outer>::new(), inner, &mut buffer);
    let coroutine = pin!(layer);
    let mut pump = Pump::<Outer, _, _>::new(coroutine, ReadBuffer::new(4, 4));
    let mut echo = Vec::new();

    let output = loop {
        match pump.resume() {
            PumpState::Yielded {
                request: ask,
                answer,
            } => match ask {
                OuterYield::Connect(_) => answer.reply(OuterOutput::Connect(Ok(Handle(2)))),
                OuterYield::Write(params) => {
                    echo.extend(params.bytes);
                    answer.reply(OuterOutput::Write(Ok(())));
                }
                OuterYield::Read(handle) => {
                    let mut answer = answer;
                    let spare = answer.spare(handle).unwrap();
                    spare[..echo.len()].copy_from_slice(&echo);
                    answer.filled(handle, echo.len());
                }
                OuterYield::Close(_) => panic!("unexpected close"),
            },
            PumpState::Complete(output) => break output,
        }
    };

    assert_eq!(output, (b'!', true));
}

/// The layer's buffer is full: the inner read fails, the bytes below stay.
#[test]
fn forward_answers_buffer_full_to_the_inner_read() {
    let inner = async {
        let io = Io::<Inner>::new();
        io.read(Handle(0), |_| ()).await.unwrap();
        io.read(Handle(0), |_| ()).await
    };

    let inner = pin!(inner);
    let mut buffer = ReadBuffer::new(2, 2);
    let layer = relay!(Inner, Io::<Outer>::new(), inner, &mut buffer);
    let coroutine = pin!(layer);
    let mut pump = Pump::<Outer, _, _>::new(coroutine, ReadBuffer::new(8, 8));

    let output = loop {
        match pump.resume() {
            PumpState::Yielded {
                request: ask,
                answer,
            } => {
                let OuterYield::Read(handle) = ask else {
                    panic!("expected a read");
                };
                let mut answer = answer;
                answer.spare(handle).unwrap()[..2].copy_from_slice(b"ab");
                answer.filled(handle, 2);
            }
            PumpState::Complete(output) => break output,
        }
    };

    let (read, _) = output;
    assert!(matches!(
        read,
        Err(StreamError::BufferFull(ReadBufferFull(2)))
    ));
    assert_eq!(pump.buffers().view(Handle(0)).data(), b"ab");
}

/// A layer buffer breaking the [`HostBuffers`] contract: its free space is
/// empty, and asking for it again, as a copy that spins would, panics.
struct EmptySpare {
    buffer: ReadBuffer,
    asked: bool,
}

impl HostBuffers for EmptySpare {
    fn spare(&mut self, _: Handle) -> Result<&mut [u8], ReadBufferFull> {
        assert!(!self.asked, "free space asked again after an empty one");
        self.asked = true;
        Ok(&mut [])
    }

    fn filled(&mut self, handle: Handle, n: usize) {
        self.buffer.filled(handle, n);
    }

    fn view(&mut self, handle: Handle) -> ReadView<'_> {
        self.buffer.view(handle)
    }

    fn consume(&mut self, handle: Handle) {
        self.buffer.consume(handle);
    }

    fn remove(&mut self, handle: Handle) {
        self.buffer.remove(handle);
    }

    fn out_of_step(&self, handle: Handle) -> bool {
        self.buffer.out_of_step(handle)
    }

    fn mark_out_of_step(&mut self, handle: Handle) {
        self.buffer.mark_out_of_step(handle);
    }
}

/// A layer buffer giving an empty free space counts as full: the inner
/// read fails at once instead of the copy spinning on it, and the bytes
/// below stay.
#[test]
fn forward_takes_an_empty_spare_for_a_full_buffer() {
    let inner = pin!(async { Io::<Inner>::new().read(Handle(0), |_| ()).await });
    let mut buffer = EmptySpare {
        buffer: ReadBuffer::new(4, 4),
        asked: false,
    };

    let layer = async {
        let io = Io::<Outer>::new();
        let mut pump = Pump::<Inner, _, _>::new(inner, &mut buffer);

        loop {
            match pump.resume() {
                PumpState::Yielded {
                    request: ask,
                    answer,
                } => {
                    ask.forward(io, answer).await;
                }
                PumpState::Complete(output) => break output,
            }
        }
    };

    let coroutine = pin!(layer);
    let mut pump = Pump::<Outer, _, _>::new(coroutine, ReadBuffer::new(8, 8));

    let output = loop {
        match pump.resume() {
            PumpState::Yielded {
                request: ask,
                answer,
            } => {
                let OuterYield::Read(handle) = ask else {
                    panic!("expected a read");
                };
                let mut answer = answer;
                answer.spare(handle).unwrap()[..2].copy_from_slice(b"ab");
                answer.filled(handle, 2);
            }
            PumpState::Complete(output) => break output,
        }
    };

    let read = output;
    assert!(matches!(
        read,
        Err(StreamError::BufferFull(ReadBufferFull(0)))
    ));
    assert_eq!(pump.buffers().view(Handle(0)).data(), b"ab");
}

vocab! {
    Closing, ClosingYield, ClosingOutput {
        Read(StreamRead),
        Close(StreamClose),
    }
}

/// A forwarded close forgets the layer's buffer; an error from below goes
/// up as is.
#[test]
fn forward_closes_the_layer_buffer_and_passes_errors_up() {
    let inner = async {
        let io = Io::<Closing>::new();
        io.read(Handle(0), |_| ()).await.unwrap();
        io.close(Handle(0)).await.unwrap();
        io.read(Handle(0), |_| ()).await
    };

    let inner = pin!(inner);
    let mut buffer = ReadBuffer::new(4, 4);
    let layer = relay!(Closing, Io::<Outer>::new(), inner, &mut buffer);
    let coroutine = pin!(layer);
    let mut pump = Pump::<Outer, _, _>::new(coroutine, ReadBuffer::new(4, 4));
    let mut reads = 0;

    let output = loop {
        match pump.resume() {
            PumpState::Yielded {
                request: ask,
                answer,
            } => match ask {
                OuterYield::Read(handle) if reads == 0 => {
                    reads += 1;
                    let mut answer = answer;
                    answer.spare(handle).unwrap()[0] = b'x';
                    answer.filled(handle, 1);
                }
                OuterYield::Read(_) => answer.fail::<StreamRead>(StreamError::Interrupted),
                OuterYield::Close(_) => answer.reply(OuterOutput::Close(Ok(()))),
                _ => panic!("unexpected request"),
            },
            PumpState::Complete(output) => break output,
        }
    };

    let (read, empty) = output;
    assert!(matches!(read, Err(StreamError::Interrupted)));
    assert!(empty);
}

/// A close the host below fails still forgets the layer's buffer for that
/// stream: the layer's pump forgot it as it handed the close out, and the
/// error goes up as is.
#[test]
fn a_close_failed_below_still_forgets_the_layer_buffer() {
    let inner = async {
        let io = Io::<Closing>::new();
        io.read(Handle(0), |_| ()).await.unwrap();
        io.close(Handle(0)).await
    };

    let inner = pin!(inner);
    let mut buffer = ReadBuffer::new(4, 4);
    let layer = relay!(Closing, Io::<Outer>::new(), inner, &mut buffer);
    let coroutine = pin!(layer);
    let mut pump = Pump::<Outer, _, _>::new(coroutine, ReadBuffer::new(4, 4));

    let output = loop {
        match pump.resume() {
            PumpState::Yielded {
                request: ask,
                answer,
            } => match ask {
                OuterYield::Read(handle) => {
                    let mut answer = answer;
                    answer.spare(handle).unwrap()[0] = b'x';
                    answer.filled(handle, 1);
                }
                OuterYield::Close(_) => answer.fail::<StreamClose>(StreamError::Interrupted),
                _ => panic!("unexpected request"),
            },
            PumpState::Complete(output) => break output,
        }
    };

    let (closed, empty) = output;
    assert!(matches!(closed, Err(StreamError::Interrupted)));
    assert!(empty);
}

vocab! {
    Clock, ClockYield, ClockOutput {
        Now(ClockNow),
        Sleep(ClockSleep),
    }
}

#[test]
fn forward_passes_time_down() {
    let inner = async {
        let io = Io::<Clock>::new();
        io.sleep(Duration::from_secs(1)).await.unwrap();
        io.now().await
    };

    let inner = pin!(inner);
    let mut buffer = ReadBuffer::new(4, 4);
    let layer = relay!(Clock, Io::<Clock>::new(), inner, &mut buffer);
    let coroutine = pin!(layer);
    let mut pump = Pump::<Clock, _, _>::new(coroutine, ReadBuffer::new(4, 4));

    let output = loop {
        match pump.resume() {
            PumpState::Yielded {
                request: ask,
                answer,
            } => match ask {
                ClockYield::Sleep(_) => answer.reply(ClockOutput::Sleep(Ok(()))),
                ClockYield::Now(()) => answer.reply(ClockOutput::Now(Duration::from_secs(5))),
            },
            PumpState::Complete(output) => break output,
        }
    };

    assert_eq!(output, (Duration::from_secs(5), true));
}

/// A group request answered with the reply of another variant.
#[test]
#[should_panic(expected = "reply of another kind")]
fn a_group_request_answered_with_another_variant() {
    let coroutine = pin!(Io::<Grouped>::new().read(Handle(0), |_| ()));
    let mut pump = Pump::<Grouped, _, _>::new(coroutine, ReadBuffer::new(4, 4));
    let PumpState::Yielded { request: _, answer } = pump.resume() else {
        panic!("a read");
    };
    answer.reply(GroupedOutput::Env(None));
    pump.resume();
}

/// The layer's pump answers its inner peeks from its own buffer: the
/// second line, brought by the first read, needs no read below.
#[test]
fn a_layer_answers_its_inner_peeks() {
    let inner = async {
        let io = Io::<Inner>::new();
        let line = |view: ReadView<'_>| {
            let mut view = view;
            let data = view.data();
            let end = data.iter().position(|byte| *byte == b'\n')?;
            view.consume(end + 1);
            Some(data[..end].to_vec())
        };
        let first = io.read_until(Handle(0), line).await.unwrap();
        let second = io.read_until(Handle(0), line).await.unwrap();
        (first, second)
    };

    let inner = pin!(inner);
    let mut buffer = ReadBuffer::new(8, 8);
    let layer = relay!(Inner, Io::<Outer>::new(), inner, &mut buffer);
    let coroutine = pin!(layer);
    let mut pump = Pump::<Outer, _, _>::new(coroutine, ReadBuffer::new(8, 8));
    let mut reads = 0;

    let output = loop {
        match pump.resume() {
            PumpState::Yielded {
                request: ask,
                mut answer,
            } => {
                let OuterYield::Read(handle) = ask else {
                    panic!("expected a read");
                };
                reads += 1;
                answer.spare(handle).unwrap()[..6].copy_from_slice(b"ab\ncd\n");
                answer.filled(handle, 6);
            }
            PumpState::Complete(output) => break output,
        }
    };

    let ((first, second), _) = output;
    assert_eq!((first, second), (b"ab".to_vec(), b"cd".to_vec()));
    assert_eq!(reads, 1);
}

/// Reads one line.
async fn line(io: Io<Inner>) -> Result<Vec<u8>, StreamError> {
    io.read_until(Handle(0), |mut view| {
        let data = view.data();
        let end = data.iter().position(|byte| *byte == b'\n')?;
        view.consume(end + 1);
        Some(data[..end].to_vec())
    })
    .await
}

/// Two layers in turn over one stream, two replies in one read: the
/// second layer starts from what the first left in the buffer they share.
#[test]
fn layers_in_turn_keep_the_unread_bytes_of_their_stream() {
    let mut buffer = ReadBuffer::new(8, 8);

    let session = async {
        let io = Io::<Outer>::new();
        let inner = pin!(line(Io::new()));
        let (first, _) = relay!(Inner, io, inner, &mut buffer).await;
        let inner = pin!(line(Io::new()));
        let (second, empty) = relay!(Inner, io, inner, &mut buffer).await;
        (first, second, empty)
    };

    let coroutine = pin!(session);
    let mut pump = Pump::<Outer, _, _>::new(coroutine, ReadBuffer::new(8, 8));
    let mut reads = 0;

    let output = loop {
        match pump.resume() {
            PumpState::Yielded {
                request: ask,
                mut answer,
            } => {
                let OuterYield::Read(handle) = ask else {
                    panic!("expected a read");
                };
                reads += 1;
                let bytes: &[u8] = if reads == 1 { b"a\nb\n" } else { b"" };
                answer.spare(handle).unwrap()[..bytes.len()].copy_from_slice(bytes);
                answer.filled(handle, bytes.len());
            }
            PumpState::Complete(output) => break output,
        }
    };

    let (first, second, empty) = output;
    assert_eq!(first.unwrap(), b"a");
    assert_eq!(second.unwrap(), b"b");
    assert!(empty);
    assert_eq!(reads, 1);
}
