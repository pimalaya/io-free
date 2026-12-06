//! The run guard: an async host dropping the future of a run in the middle
//! of a command refuses its next one, and a run that completes leaves the
//! stream in step.

use std::{
    cell::RefCell,
    future::{Future, poll_fn},
    mem,
    pin::{Pin, pin},
    rc::Rc,
    task::{Context, Poll, Waker},
};

use io_free::{
    buffer::{HostBuffers, ReadBuffer},
    io::Io,
    net::*,
    pump::{Pump, PumpState},
    run::{RunDropped, RunGuard},
    vocab,
};

vocab! {
    App, AppYield, AppOutput {
        Read(NetRead),
        Write(NetWrite),
    }
}

const H: Handle = Handle(0);

/// The bytes a peer sent that the host did not read yet, shared with the
/// test standing for the peer.
type Wire = Rc<RefCell<Vec<u8>>>;

/// An async host over one stream: a read waits until the peer sent
/// something, and a [`RunGuard`] is held across each run.
struct Host {
    wire: Wire,
    written: Vec<u8>,
    buffer: ReadBuffer,
    out_of_step: bool,
}

impl Host {
    fn new(wire: &Wire) -> Self {
        Self {
            wire: wire.clone(),
            written: Vec::new(),
            buffer: ReadBuffer::new(64, 64),
            out_of_step: false,
        }
    }

    async fn run<F: Future>(&mut self, coroutine: F) -> Result<F::Output, RunDropped> {
        let guard = RunGuard::arm(&mut self.out_of_step)?;
        let coroutine = pin!(coroutine);
        let mut pump = Pump::<App, _, _>::new(coroutine, &mut self.buffer);

        let output = loop {
            match pump.resume() {
                PumpState::Yielded {
                    request: AppYield::Write((_, bytes)),
                    answer,
                } => {
                    self.written.extend(bytes);
                    answer.reply(AppOutput::Write(Ok(())));
                }
                PumpState::Yielded {
                    request: AppYield::Read((handle, _)),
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
        };

        guard.disarm();
        Ok(output)
    }
}

/// Sends `tag` as a command and reads one line, its reply.
async fn command(io: Io<App>, tag: &str) -> Result<Vec<u8>, NetError> {
    io.write(H, &[tag.as_bytes(), b" NOOP\r\n"]).await?;

    let line = io.read_until(H, |mut view| {
        let data = view.data();
        let end = data.iter().position(|byte| *byte == b'\n')?;
        view.consume(end + 1);
        Some(data[..end + 1].to_vec())
    });

    line.await
}

/// Polls `future` once, as a runtime would.
fn poll<F: Future>(future: Pin<&mut F>) -> Poll<F::Output> {
    future.poll(&mut Context::from_waker(Waker::noop()))
}

/// The reply of the dropped command comes after its future is gone: the
/// next command would read it as its own, so the host refuses that command
/// before writing or reading anything.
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
    wire.borrow_mut().extend_from_slice(b"a1 OK\r\n");

    let second = {
        let second = pin!(host.run(command(io, "a2")));
        poll(second)
    };
    let Poll::Ready(refused) = second else {
        panic!("the second run waited");
    };

    let err = refused.unwrap_err();
    assert_eq!(err, RunDropped);
    assert_eq!(
        err.to_string(),
        "Stream out of step after a run dropped mid-command"
    );
    assert_eq!(host.written, b"a1 NOOP\r\n");
    assert_eq!(*wire.borrow(), b"a1 OK\r\n");
    assert!(host.buffer.view(H).data().is_empty());

    let third = {
        let third = pin!(host.run(command(io, "a3")));
        poll(third)
    };
    assert!(matches!(third, Poll::Ready(Err(RunDropped))));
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
        assert_eq!(reply.unwrap().unwrap(), b"a1 OK\r\n");
    }

    assert!(!host.out_of_step);
    wire.borrow_mut().extend_from_slice(b"a2 OK\r\n");

    let second = {
        let second = pin!(host.run(command(io, "a2")));
        poll(second)
    };
    let Poll::Ready(reply) = second else {
        panic!("the second run waits");
    };
    assert_eq!(reply.unwrap().unwrap(), b"a2 OK\r\n");
    assert_eq!(host.written, b"a1 NOOP\r\na2 NOOP\r\n");
}
