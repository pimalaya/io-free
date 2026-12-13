//! # Dropped runs
//!
//! A run dropped mid-command: the pump marks the open streams it touched
//! out of step, and every later request on one of them is refused, as a
//! lost connection, until the stream is closed. Other streams, and new
//! ones, run.

use std::{
    cell::RefCell,
    future::{Future, poll_fn},
    mem,
    panic::{self, AssertUnwindSafe},
    pin::{Pin, pin},
    rc::Rc,
    task::{Context, Poll, Waker},
    time::Duration,
};

use io_free::{
    buffer::{Handle, HostBuffers, ReadBuffer, ReadBufferNone, ReadBuffers},
    io::Io,
    pump::{Pump, PumpState, RUN_STREAMS, Refused},
    vocab,
};

use common::{
    ClockNow, StreamClose, StreamConnect, StreamError, StreamRead, StreamWait, StreamWrite,
    TestAnswer, TestAsk, Watch,
};

mod common;

vocab! {
    App, AppYield, AppOutput {
        Read(StreamRead),
        Write(StreamWrite),
    }
}

vocab! {
    Clock, ClockYield, ClockOutput {
        Now(ClockNow),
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
                    request: AppYield::Read(handle),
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
                    answer.spare(handle).unwrap()[..sent.len()].copy_from_slice(&sent);
                    answer.filled(handle, sent.len());
                }
                PumpState::Complete(output) => break output,
            }
        }
    }

    /// Gives up the stream out of step for a new one under the same handle:
    /// removing it clears its mark.
    fn reconnect(&mut self) {
        self.wire.borrow_mut().clear();
        self.buffer.remove(H);
    }
}

/// Reads one line, a reply.
async fn line(io: Io<App>) -> Result<Vec<u8>, StreamError> {
    let line = io.read_until(H, |mut view| {
        let data = view.data();
        let end = data.iter().position(|byte| *byte == b'\n')?;
        view.consume(end + 1);
        Some(data[..end + 1].to_vec())
    });

    line.await
}

/// Sends `tag` as a command and reads one line, its reply.
async fn command(io: Io<App>, tag: &str) -> Result<Vec<u8>, StreamError> {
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
fn is_out_of_step(err: &StreamError) -> bool {
    matches!(err, StreamError::Refused(Refused::OutOfStep))
}

/// The reply of the dropped command comes after its future is gone: the
/// next command would read it as its own, so the pump refuses it before
/// the host writes or reads anything.
///
/// The stream is marked with nothing buffered: the mark follows the
/// streams a run touched, not the bytes it left.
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
    assert!(host.buffer.view(H).data().is_empty());
    assert!(host.buffer.out_of_step(H));
    wire.borrow_mut().extend_from_slice(b"a1 OK\r\n");

    let err = run_once(&mut host, command(io, "a2")).unwrap_err();
    assert!(is_out_of_step(&err));
    assert_eq!(*wire.borrow(), b"a1 OK\r\n");
    assert!(host.buffer.view(H).data().is_empty());

    let err = run_once(&mut host, command(io, "a3")).unwrap_err();
    assert!(is_out_of_step(&err));
    assert!(host.buffer.out_of_step(H));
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

    assert!(!host.buffer.out_of_step(H));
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
    assert!(!host.buffer.out_of_step(H));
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

/// A clock touches no stream: a clock run dropped marks nothing, and a
/// stream out of step refuses no clock request nor loses its mark to one.
///
/// Under the set-wide rule the dropped clock run marked the whole set; a
/// run now marks only the streams it touched.
#[test]
fn requests_touching_no_stream_reach_the_host() {
    let mut buffers = ReadBufferNone::default();
    let now = async || Io::<Clock>::new().now().await;

    {
        let first = pin!(now());
        let mut pump = Pump::<Clock, _, _>::new(first, &mut buffers);
        assert!(matches!(pump.resume(), PumpState::Yielded { .. }));
    }

    assert!(!buffers.out_of_step(H));
    buffers.mark_out_of_step(H);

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
    assert!(pump.buffers().out_of_step(H));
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
                request: AppYield::Read(handle),
                mut answer,
            } => {
                answer.spare(handle).unwrap()[..4].copy_from_slice(b"ok\r\n");
                answer.filled(handle, 4);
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
    assert!(!pump.buffers().out_of_step(H));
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

    assert!(!buffer.out_of_step(H));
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
    assert!(buffer.out_of_step(H));
}

vocab! {
    Session, SessionYield, SessionOutput {
        Connect(StreamConnect),
        Read(StreamRead),
        Write(StreamWrite),
        Close(StreamClose),
    }
}

/// An async host over several streams sharing one set of read buffers, as
/// an application's stream module: each run borrows them, a connect takes the
/// lowest free handle (a closed one is reused), and a read waits until the
/// peer sent something on that stream.
struct Streams {
    wires: Vec<(Handle, Wire)>,
    written: Vec<(Handle, Vec<u8>)>,
    buffers: ReadBuffers,
    /// What the peer of the next stream opened sends at once.
    next: Vec<u8>,
}

impl Streams {
    fn new() -> Self {
        Self {
            wires: Vec::new(),
            written: Vec::new(),
            buffers: ReadBuffers::new(64, 64),
            next: Vec::new(),
        }
    }

    /// What the peer of `handle` sent and the host did not read yet.
    fn wire(&self, handle: Handle) -> Wire {
        let (_, wire) = self.wires.iter().find(|(h, _)| *h == handle).unwrap();
        wire.clone()
    }

    /// What was written on `handle`, in order.
    fn written(&self, handle: Handle) -> Vec<u8> {
        let mut bytes = Vec::new();

        for (h, written) in &self.written {
            if *h == handle {
                bytes.extend(written);
            }
        }

        bytes
    }

    async fn run<F: Future>(&mut self, coroutine: F) -> F::Output {
        let coroutine = pin!(coroutine);
        let mut pump = Pump::<Session, _, _>::new(coroutine, &mut self.buffers);

        loop {
            match pump.resume() {
                PumpState::Yielded {
                    request: SessionYield::Connect(_),
                    answer,
                } => {
                    let free = (1..)
                        .map(Handle)
                        .find(|h| !self.wires.iter().any(|(open, _)| open == h));
                    let handle = free.unwrap();
                    let wire = Rc::new(RefCell::new(mem::take(&mut self.next)));
                    self.wires.push((handle, wire));
                    answer.reply(SessionOutput::Connect(Ok(handle)));
                }
                PumpState::Yielded {
                    request: SessionYield::Write(params),
                    answer,
                } => {
                    self.written.push((params.handle, params.bytes));
                    answer.reply(SessionOutput::Write(Ok(())));
                }
                PumpState::Yielded {
                    request: SessionYield::Read(handle),
                    mut answer,
                } => {
                    let (_, wire) = self.wires.iter().find(|(h, _)| *h == handle).unwrap();
                    let sent = poll_fn(|_| {
                        let mut wire = wire.borrow_mut();

                        match wire.is_empty() {
                            true => Poll::Pending,
                            false => Poll::Ready(mem::take(&mut *wire)),
                        }
                    });

                    let sent = sent.await;
                    answer.spare(handle).unwrap()[..sent.len()].copy_from_slice(&sent);
                    answer.filled(handle, sent.len());
                }
                PumpState::Yielded {
                    request: SessionYield::Close(handle),
                    answer,
                } => {
                    self.wires.retain(|(h, _)| *h != handle);
                    answer.reply(SessionOutput::Close(Ok(())));
                }
                PumpState::Complete(output) => break output,
            }
        }
    }
}

/// Opens a stream.
async fn open(io: Io<Session>) -> Result<Handle, StreamError> {
    io.connect("imap").await
}

/// Sends `tag` as a command on `handle` and reads one line, its reply.
async fn send(io: Io<Session>, handle: Handle, tag: &str) -> Result<Vec<u8>, StreamError> {
    io.write(handle, &[tag.as_bytes(), b" FETCH\r\n"]).await?;

    let line = io.read_until(handle, |mut view| {
        let data = view.data();
        let end = data.iter().position(|byte| *byte == b'\n')?;
        view.consume(end + 1);
        Some(data[..end + 1].to_vec())
    });

    line.await
}

/// Runs `coroutine` on `host` and polls it once, expecting it done.
fn streams_once<F: Future>(host: &mut Streams, coroutine: F) -> F::Output {
    let run = pin!(host.run(coroutine));

    match poll(run) {
        Poll::Ready(output) => output,
        Poll::Pending => panic!("the run waited"),
    }
}

/// A worker times out a fetch on one account, then moves on over the same
/// buffers: the stream of the dropped run is refused until closed, a new
/// stream to another server runs, and a stream reopened under the closed
/// handle's number runs too.
#[test]
fn a_run_dropped_mid_reply_refuses_only_its_stream() {
    let mut host = Streams::new();
    let io = Io::<Session>::new();

    let a = streams_once(&mut host, open(io)).unwrap();
    assert_eq!(a, Handle(1));
    host.wire(a).borrow_mut().extend_from_slice(b"* 1 FE");

    {
        let fetch = pin!(host.run(send(io, a, "a1")));
        assert!(poll(fetch).is_pending());
    }

    assert_eq!(host.buffers.view(a).data(), b"* 1 FE");
    host.wire(a)
        .borrow_mut()
        .extend_from_slice(b"TCH\r\na1 OK\r\n");

    host.next = b"b1 OK\r\n".to_vec();
    let b = streams_once(&mut host, async {
        let b = open(io).await?;
        send(io, b, "b1").await.map(|reply| (b, reply))
    });
    let (b, reply) = b.unwrap();
    assert_eq!(b, Handle(2));
    assert_eq!(reply, b"b1 OK\r\n");

    let err = streams_once(&mut host, send(io, a, "a2")).unwrap_err();
    assert!(is_out_of_step(&err));
    assert_eq!(host.written(a), b"a1 FETCH\r\n");
    assert_eq!(*host.wire(a).borrow(), b"TCH\r\na1 OK\r\n");
    assert_eq!(host.buffers.view(a).data(), b"* 1 FE");

    streams_once(&mut host, io.close(a)).unwrap();

    host.next = b"c1 OK\r\n".to_vec();
    let c = streams_once(&mut host, async {
        let c = open(io).await?;
        send(io, c, "c1").await.map(|reply| (c, reply))
    });
    let (c, reply) = c.unwrap();
    assert_eq!(c, a);
    assert_eq!(reply, b"c1 OK\r\n");
    assert_eq!(host.written(c), b"a1 FETCH\r\nc1 FETCH\r\n");
}

/// A run closing a stream no longer holds it: dropped later, it marks only
/// the streams still open, so a host reusing the closed number starts it
/// clean.
#[test]
fn a_run_dropped_after_a_close_marks_only_its_open_streams() {
    let mut host = Streams::new();
    let io = Io::<Session>::new();

    {
        let run = pin!(host.run(async {
            let a = open(io).await?;
            let b = open(io).await?;
            io.write(a, &[b"a1 LOGOUT\r\n"]).await?;
            io.close(a).await?;
            send(io, b, "b1").await
        }));
        assert!(poll(run).is_pending());
    }

    assert!(!host.buffers.out_of_step(Handle(1)));
    assert!(host.buffers.out_of_step(Handle(2)));
}

/// A run touches at most [`RUN_STREAMS`] open streams at once: one more is
/// refused unseen by the host, since a dropped run could not mark it, and a
/// close makes room.
#[test]
fn a_run_touching_too_many_streams_is_refused_until_one_closes() {
    let mut host = Streams::new();
    let io = Io::<Session>::new();

    let (refused, written) = streams_once(&mut host, async {
        let mut handles = Vec::new();

        for _ in 0..=RUN_STREAMS {
            let handle = open(io).await.unwrap();
            handles.push(handle);
        }

        for handle in &handles[..RUN_STREAMS] {
            io.write(*handle, &[b"x"]).await.unwrap();
        }

        let last = handles[RUN_STREAMS];
        let refused = io.write(last, &[b"x"]).await.unwrap_err();
        io.close(handles[0]).await.unwrap();
        let written = io.write(last, &[b"x"]).await;
        (refused, written)
    });

    assert!(matches!(
        refused,
        StreamError::Refused(Refused::TooManyStreams)
    ));
    written.unwrap();
    assert_eq!(host.written(Handle(RUN_STREAMS as u32 + 1)), b"x");
}

vocab! {
    Push, PushYield, PushOutput {
        Connect(StreamConnect),
        Write(StreamWrite),
        Wait(StreamWait),
    }
}

/// A wait on `handles`, failing as the host or the pump answers it.
fn wait_on(
    io: Io<Push>,
    handles: &[Handle],
) -> impl Future<Output = Result<(), StreamError>> + use<> {
    io.wait(Watch::of(handles), |_| ())
}

/// A wait dropped mid-run marks every stream it watched: a later wait
/// watching one of them is refused whole, unseen by the host, and a peek on
/// one is lent no byte. A write on another stream, and a connect, reach
/// the host.
#[test]
fn a_dropped_wait_marks_every_stream_it_watched() {
    let mut buffers = ReadBuffers::new(64, 64);
    let (one, two, three) = (Handle(1), Handle(2), Handle(3));
    let io = Io::<Push>::new();

    {
        let first = pin!(wait_on(io, &[one, two]));
        let mut pump = Pump::<Push, _, _>::new(first, &mut buffers);
        let PumpState::Yielded { request, .. } = pump.resume() else {
            panic!("the wait completed");
        };
        assert!(matches!(request, PushYield::Wait(_)));
    }

    assert!(buffers.out_of_step(one) && buffers.out_of_step(two));
    assert!(!buffers.out_of_step(three));

    for handle in [one, three] {
        buffers.spare(handle).unwrap()[..2].copy_from_slice(b"hi");
        buffers.filled(handle, 2);
    }

    let next = pin!(async {
        let refused = wait_on(io, &[two, three]).await;
        let withheld = io.peek(one, |view| view.data().len()).await;
        let lent = io.peek(three, |view| view.data().len()).await;
        let written = io.write(three, &[b"q"]).await;
        let connected = io.connect("peer").await;
        (refused, withheld, lent, written, connected)
    });
    let mut pump = Pump::<Push, _, _>::new(next, &mut buffers);

    let PumpState::Yielded {
        request: PushYield::Write(params),
        answer,
    } = pump.resume()
    else {
        panic!("the write did not reach the host first");
    };
    assert_eq!(params.handle, three);
    answer.reply(PushOutput::Write(Ok(())));

    let PumpState::Yielded {
        request: PushYield::Connect(_),
        answer,
    } = pump.resume()
    else {
        panic!("the connect did not reach the host");
    };
    answer.reply(PushOutput::Connect(Ok(Handle(4))));

    let PumpState::Complete((refused, withheld, lent, written, connected)) = pump.resume() else {
        panic!("the run did not complete");
    };
    assert!(is_out_of_step(&refused.unwrap_err()));
    assert_eq!((withheld, lent), (0, 2));
    written.unwrap();
    assert_eq!(connected.unwrap(), Handle(4));
}

/// A close run through a pump on a stream out of step goes through, and
/// the pump forgets the stream's bytes and mark as it hands it out: the
/// host forgets nothing, and the stream runs again.
#[test]
fn a_close_run_through_the_pump_brings_its_stream_back_in_step() {
    let mut buffers = ReadBuffers::new(64, 64);
    let io = Io::<Session>::new();
    let h = Handle(1);

    buffers.spare(h).unwrap()[..3].copy_from_slice(b"old");
    buffers.filled(h, 3);
    buffers.mark_out_of_step(h);

    let run = pin!(async {
        let refused = io.write(h, &[b"x"]).await;
        let closed = io.close(h).await;
        let written = io.write(h, &[b"y"]).await;
        let unread = io.peek(h, |view| view.data().len()).await;
        (refused, closed, written, unread)
    });
    let mut pump = Pump::<Session, _, _>::new(run, &mut buffers);
    let mut asked = Vec::new();

    let (refused, closed, written, unread) = loop {
        match pump.resume() {
            PumpState::Yielded {
                request: SessionYield::Close(handle),
                answer,
            } => {
                asked.push(format!("close {}", handle.0));
                answer.reply(SessionOutput::Close(Ok(())));
            }
            PumpState::Yielded {
                request: SessionYield::Write(params),
                answer,
            } => {
                asked.push(format!("write {}", params.handle.0));
                answer.reply(SessionOutput::Write(Ok(())));
            }
            PumpState::Yielded { .. } => panic!("unexpected request"),
            PumpState::Complete(output) => break output,
        }
    };

    assert!(is_out_of_step(&refused.unwrap_err()));
    closed.unwrap();
    written.unwrap();
    assert_eq!(unread, 0);
    assert_eq!(asked, ["close 1", "write 1"]);
    drop(pump);
    assert!(!buffers.out_of_step(h));
}

/// A pump dropped once it handed out a close, before the host answered it,
/// has already forgotten the closed stream: its bytes and mark are gone, and
/// the drop marks nothing, the stream having left the run's open streams.
#[test]
fn a_pump_dropped_with_its_close_unanswered_forgets_the_stream() {
    let mut buffers = ReadBuffers::new(64, 64);
    let one = Handle(1);
    let io = Io::<Session>::new();

    buffers.spare(one).unwrap()[..2].copy_from_slice(b"hi");
    buffers.filled(one, 2);
    buffers.mark_out_of_step(one);

    {
        let run = pin!(async { io.close(one).await });
        let mut pump = Pump::<Session, _, _>::new(run, &mut buffers);
        let PumpState::Yielded { request, .. } = pump.resume() else {
            panic!("the close completed");
        };
        assert!(matches!(request, SessionYield::Close(handle) if handle == one));
    }

    assert!(buffers.view(one).data().is_empty());
    assert!(!buffers.out_of_step(one));
}
