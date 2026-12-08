//! # Dropped runs
//!
//! A run dropped mid-command: the pump marks its buffers out of step until
//! its coroutine completes, and a pump started on buffers so marked refuses
//! every stream request, as a lost connection, until the host recovers.

use std::{
    cell::RefCell,
    error::Error,
    future::{Future, poll_fn},
    mem,
    panic::{self, AssertUnwindSafe},
    pin::{Pin, pin},
    rc::Rc,
    task::{Context, Poll, Waker},
    time::Duration,
};

use io_free::{
    buffer::{HostBuffers, ReadBuffer, ReadBufferNone},
    io::Io,
    net::*,
    pump::{Pump, PumpState},
    time::TimeNow,
    vocab,
};

vocab! {
    App, AppYield, AppOutput {
        Read(NetRead),
        Write(NetWrite),
    }
}

vocab! {
    Clock, ClockYield, ClockOutput {
        Now(TimeNow),
    }
}

const H: Handle = Handle(0);

/// The bytes a peer sent that the host did not read yet, shared with the
/// test standing for the peer.
type Wire = Rc<RefCell<Vec<u8>>>;

/// An async host over one stream, lending its buffer to each run: a read
/// waits until the peer sent something.
struct Host {
    wire: Wire,
    written: Vec<u8>,
    buffer: ReadBuffer,
}

impl Host {
    fn new(wire: &Wire) -> Self {
        Self {
            wire: wire.clone(),
            written: Vec::new(),
            buffer: ReadBuffer::new(64, 64),
        }
    }

    async fn run<F: Future>(&mut self, coroutine: F) -> F::Output {
        let coroutine = pin!(coroutine);
        let mut pump = Pump::<App, _, _>::new(coroutine, &mut self.buffer);

        loop {
            match pump.resume() {
                PumpState::Yielded {
                    request: AppYield::Write(params),
                    answer,
                } => {
                    self.written.extend(params.bytes);
                    answer.reply(AppOutput::Write(Ok(())));
                }
                PumpState::Yielded {
                    request: AppYield::Read(params),
                    mut answer,
                } => {
                    let wire = &self.wire;
                    let sent = poll_fn(|_| {
                        let mut wire = wire.borrow_mut();

                        match wire.is_empty() {
                            true => Poll::Pending,
                            false => Poll::Ready(mem::take(&mut *wire)),
                        }
                    });

                    let sent = sent.await;
                    answer.spare(params.handle).unwrap()[..sent.len()].copy_from_slice(&sent);
                    answer.filled(params.handle, sent.len());
                }
                PumpState::Complete(output) => break output,
            }
        }
    }

    /// Gives up the stream out of step for a new one.
    fn reconnect(&mut self) {
        self.wire.borrow_mut().clear();
        self.buffer.remove(H);
        self.buffer.set_out_of_step(false);
    }
}

/// Reads one line, a reply.
async fn line(io: Io<App>) -> Result<Vec<u8>, NetError> {
    let line = io.read_until(H, |mut view| {
        let data = view.data();
        let end = data.iter().position(|byte| *byte == b'\n')?;
        view.consume(end + 1);
        Some(data[..end + 1].to_vec())
    });

    line.await
}

/// Sends `tag` as a command and reads one line, its reply.
async fn command(io: Io<App>, tag: &str) -> Result<Vec<u8>, NetError> {
    io.write(H, &[tag.as_bytes(), b" NOOP\r\n"]).await?;
    line(io).await
}

/// Polls `future` once, as a runtime would.
fn poll<F: Future>(future: Pin<&mut F>) -> Poll<F::Output> {
    future.poll(&mut Context::from_waker(Waker::noop()))
}

/// Runs `coroutine` on `host` and polls it once, expecting it done.
fn run_once<F: Future>(host: &mut Host, coroutine: F) -> F::Output {
    let run = pin!(host.run(coroutine));

    match poll(run) {
        Poll::Ready(output) => output,
        Poll::Pending => panic!("the run waited"),
    }
}

/// Whether `err` is the refusal of a stream out of step.
fn is_out_of_step(err: &NetError) -> bool {
    let source = err.source().and_then(|source| source.downcast_ref());
    matches!(err, NetError::Failed(_)) && source == Some(&NetOutOfStep)
}

/// The reply of the dropped command comes after its future is gone: the
/// next command would read it as its own, so the pump refuses it before
/// the host writes or reads anything.
#[test]
fn a_run_dropped_mid_command_refuses_the_next() {
    let wire = Wire::default();
    let mut host = Host::new(&wire);
    let io = Io::<App>::new();

    {
        let first = pin!(host.run(command(io, "a1")));
        assert!(poll(first).is_pending());
    }

    assert_eq!(host.written, b"a1 NOOP\r\n");
    assert!(host.buffer.out_of_step());
    wire.borrow_mut().extend_from_slice(b"a1 OK\r\n");

    let err = run_once(&mut host, command(io, "a2")).unwrap_err();
    assert!(is_out_of_step(&err));
    assert_eq!(
        err.source().unwrap().to_string(),
        "Stream out of step after a run dropped mid-command"
    );
    assert_eq!(host.written, b"a1 NOOP\r\n");
    assert_eq!(*wire.borrow(), b"a1 OK\r\n");
    assert!(host.buffer.view(H).data().is_empty());

    let err = run_once(&mut host, command(io, "a3")).unwrap_err();
    assert!(is_out_of_step(&err));
    assert!(host.buffer.out_of_step());
}

/// A run pending for a while then completing is no dropped run.
#[test]
fn a_completed_run_leaves_the_stream_in_step() {
    let wire = Wire::default();
    let mut host = Host::new(&wire);
    let io = Io::<App>::new();

    {
        let mut first = pin!(host.run(command(io, "a1")));
        assert!(poll(first.as_mut()).is_pending());

        wire.borrow_mut().extend_from_slice(b"a1 OK\r\n");
        let Poll::Ready(reply) = poll(first) else {
            panic!("the first run still waits");
        };
        assert_eq!(reply.unwrap(), b"a1 OK\r\n");
    }

    assert!(!host.buffer.out_of_step());
    wire.borrow_mut().extend_from_slice(b"a2 OK\r\n");

    let reply = run_once(&mut host, command(io, "a2"));
    assert_eq!(reply.unwrap(), b"a2 OK\r\n");
    assert_eq!(host.written, b"a1 NOOP\r\na2 NOOP\r\n");
}

/// A host giving up the stream out of step for a new one, and clearing the
/// mark, runs commands again.
#[test]
fn a_new_stream_runs_again() {
    let wire = Wire::default();
    let mut host = Host::new(&wire);
    let io = Io::<App>::new();

    {
        let first = pin!(host.run(command(io, "a1")));
        assert!(poll(first).is_pending());
    }

    wire.borrow_mut().extend_from_slice(b"a1 OK\r\n");
    host.reconnect();
    wire.borrow_mut().extend_from_slice(b"a2 OK\r\n");

    let reply = run_once(&mut host, command(io, "a2"));
    assert_eq!(reply.unwrap(), b"a2 OK\r\n");
    assert!(!host.buffer.out_of_step());
}

/// A host returning before resuming its pump leaves the reply it read in
/// the buffer: the next run, starting with a read, would complete on it
/// with no request, so its peek sees no byte and its read is refused.
#[test]
fn a_refused_run_sees_no_byte_left_by_the_dropped_one() {
    let mut buffer = ReadBuffer::new(64, 64);

    {
        let first = pin!(line(Io::<App>::new()));
        let mut pump = Pump::<App, _, _>::new(first, &mut buffer);

        let PumpState::Yielded { mut answer, .. } = pump.resume() else {
            panic!("the first run completed");
        };

        answer.spare(H).unwrap()[..7].copy_from_slice(b"a1 OK\r\n");
        answer.filled(H, 7);
    }

    let unread = async |io: Io<App>| io.peek(H, |view| view.data().len()).await;
    let next = pin!(async {
        let io = Io::<App>::new();
        (unread(io).await, line(io).await)
    });
    let mut pump = Pump::<App, _, _>::new(next, &mut buffer);

    let PumpState::Complete((unread, line)) = pump.resume() else {
        panic!("the refused run reached the host");
    };
    assert_eq!(unread, 0);
    assert!(is_out_of_step(&line.unwrap_err()));
    assert_eq!(pump.buffers().view(H).data(), b"a1 OK\r\n");
}

/// A pump over [`ReadBufferNone`], lent across runs, refuses nothing: a
/// clock touches no stream. A refused run completing leaves the mark.
#[test]
fn requests_touching_no_stream_reach_the_host() {
    let mut buffers = ReadBufferNone::default();
    let now = async || Io::<Clock>::new().now().await;

    {
        let first = pin!(now());
        let mut pump = Pump::<Clock, _, _>::new(first, &mut buffers);
        assert!(matches!(pump.resume(), PumpState::Yielded { .. }));
    }

    assert!(buffers.out_of_step());

    let next = pin!(now());
    let mut pump = Pump::<Clock, _, _>::new(next, &mut buffers);

    let PumpState::Yielded { answer, .. } = pump.resume() else {
        panic!("the clock was refused");
    };
    answer.reply(ClockOutput::Now(Duration::from_secs(1)));

    let PumpState::Complete(now) = pump.resume() else {
        panic!("the run did not complete");
    };
    assert_eq!(now, Duration::from_secs(1));
    assert!(pump.buffers().out_of_step());
}

/// A host answering a request with a pump of its own over the same
/// buffers, lent through the answer, as a layer run by the host does: the
/// live pump around it marked nothing, so the nested one runs.
#[test]
fn a_pump_nested_in_an_answer_runs() {
    let mut buffer = ReadBuffer::new(64, 64);
    let outer = pin!(Io::<App>::new().write(H, &[b"x"]));
    let mut pump = Pump::<App, _, _>::new(outer, &mut buffer);

    let PumpState::Yielded { mut answer, .. } = pump.resume() else {
        panic!("the outer run completed");
    };

    let inner = pin!(line(Io::<App>::new()));
    let mut nested = Pump::<App, _, _>::new(inner, answer.buffers());

    let line = loop {
        match nested.resume() {
            PumpState::Yielded {
                request: AppYield::Read(params),
                mut answer,
            } => {
                answer.spare(params.handle).unwrap()[..4].copy_from_slice(b"ok\r\n");
                answer.filled(params.handle, 4);
            }
            PumpState::Yielded { .. } => panic!("the nested run wrote"),
            PumpState::Complete(line) => break line,
        }
    };

    drop(nested);
    assert_eq!(line.unwrap(), b"ok\r\n");
    answer.reply(AppOutput::Write(Ok(())));

    let PumpState::Complete(written) = pump.resume() else {
        panic!("the outer run did not complete");
    };
    written.unwrap();
    assert!(!pump.buffers().out_of_step());
}

/// A pump never resumed handed nothing to the host: dropping it leaves the
/// buffers in step.
#[test]
fn a_pump_never_resumed_marks_nothing() {
    let mut buffer = ReadBuffer::new(64, 64);

    {
        let coroutine = pin!(command(Io::<App>::new(), "a1"));
        let _pump = Pump::<App, _, _>::new(coroutine, &mut buffer);
    }

    assert!(!buffer.out_of_step());
}

/// A host panicking mid-run, its pump dropped while unwinding, leaves the
/// buffers out of step.
#[test]
fn a_run_unwound_mid_command_marks_the_buffers() {
    let mut buffer = ReadBuffer::new(64, 64);

    let unwound = panic::catch_unwind(AssertUnwindSafe(|| {
        let coroutine = pin!(command(Io::<App>::new(), "a1"));
        let mut pump = Pump::<App, _, _>::new(coroutine, &mut buffer);
        let _ = pump.resume();
        panic!("the host failed");
    }));

    assert!(unwound.is_err());
    assert!(buffer.out_of_step());
}
