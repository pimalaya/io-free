//! # Asynchronous catalogue
//!
//! A catalogue declared with `app_async!` over hand-written asynchronous
//! modules, run by a minimal executor: a connect fronted by a decision
//! coroutine boxed once per run, a run future that is `Send`, a run
//! dropped mid-read whose stream a run of its close brings back in step,
//! lines following their `#[cfg]`, and a run dropped over read buffers a
//! session keeps.

use std::{
    collections::VecDeque,
    future::Future,
    pin::pin,
    task::{Context, Poll, Waker},
};

use io_free::{
    buffer::{Handle, HostBuffers, ReadBuffers},
    io::Io,
    pump::Refused,
    run::RunAsync,
    vocab::Yields,
};

use common::{StreamConnect, StreamError, StreamRead, TestAsk};

mod common;

/// A stream module answering after a pending poll, with a front opening
/// each connection to the endpoint `TARGET` names, or the one asked.
mod stream_async {
    use std::{collections::VecDeque, future::Future, task::Poll};

    use io_free::{
        app::{self, ServeAsync},
        buffer::{Handle, HostBuffers},
        io::Io,
        pump::Answer,
        vocab::Yields,
    };

    use crate::common::{
        EnvGet, Stream, StreamClose, StreamConnect, StreamIo, StreamOpen, StreamOpenIo, StreamSlot,
        StreamYield, TestAnswer, TestAsk,
    };

    /// What the host saw, and what its peer sends, one entry per read.
    #[derive(Default)]
    pub struct StreamAsync {
        pub reads: VecDeque<&'static [u8]>,
        pub seen: Vec<String>,
        next: u32,
    }

    impl app::Module<'_> for StreamAsync {
        type Vocab = Stream;
        type View = ();

        fn new((): ()) -> Self {
            Self::default()
        }
    }

    impl<V> ServeAsync<Stream, V> for StreamAsync
    where
        V: StreamIo + StreamOpenIo + Yields<EnvGet>,
    {
        async fn serve<B: HostBuffers>(&mut self, ask: StreamYield, mut answer: Answer<'_, V, B>) {
            let mut polled = false;

            let reads = &self.reads;
            let ready = std::future::poll_fn(|_| match polled && !reads.is_empty() {
                true => Poll::Ready(()),
                false => {
                    polled = true;
                    Poll::Pending
                }
            });

            match ask {
                StreamYield::Open(endpoint) => {
                    self.next += 1;
                    self.seen.push(format!("open {endpoint}"));
                    answer.reply(<V as Yields<StreamOpen>>::reply(Ok(Handle(self.next))));
                }
                StreamYield::Read(handle) => {
                    ready.await;
                    let bytes = self.reads.pop_front().unwrap();
                    self.seen.push(format!("read {}", handle.0));
                    answer.spare(handle).unwrap()[..bytes.len()].copy_from_slice(bytes);
                    answer.filled(handle, bytes.len());
                }
                StreamYield::Close(handle) => {
                    self.seen.push(format!("close {}", handle.0));
                    answer.reply(<V as Yields<StreamClose>>::reply(Ok(())));
                }
                _ => panic!("unexpected stream request"),
            }
        }

        fn front(
            &self,
            io: Io<V>,
            ask: StreamYield,
        ) -> Result<impl Future<Output = V::Output<'static>> + use<V>, StreamYield> {
            match ask {
                StreamYield::Connect(endpoint) => Ok(async move {
                    let endpoint = io.env_get("TARGET").await.unwrap_or(endpoint);
                    <V as Yields<StreamConnect>>::reply(io.open(&endpoint).await)
                }),
                ask => Err(ask),
            }
        }
    }

    /// The module `app_async!` reads.
    pub type Module<'a> = StreamAsync;

    /// Its slot.
    pub type Slot = StreamSlot;
}

/// An environment answering after a pending poll.
mod env_async {
    use std::task::Poll;

    use io_free::{
        app::{self, ServeAsync},
        buffer::HostBuffers,
        pump::Answer,
        vocab::Yields,
    };

    use crate::common::{EnvGet, EnvSlot};

    /// Names `TARGET` only.
    pub struct EnvAsync;

    impl app::Module<'_> for EnvAsync {
        type Vocab = EnvGet;
        type View = ();

        fn new((): ()) -> Self {
            Self
        }
    }

    impl<V: Yields<EnvGet>> ServeAsync<EnvGet, V> for EnvAsync {
        async fn serve<B: HostBuffers>(&mut self, name: String, answer: Answer<'_, V, B>) {
            let mut polled = false;

            let ready = std::future::poll_fn(|_| match polled {
                true => Poll::Ready(()),
                false => {
                    polled = true;
                    Poll::Pending
                }
            });

            ready.await;
            let value = (name == "TARGET").then(|| String::from("/run/target"));
            answer.reply(V::reply(value));
        }
    }

    /// The module `app_async!` reads.
    pub type Module<'a> = EnvAsync;

    /// Its slot.
    pub type Slot = EnvSlot;
}

mod tokio_like {
    io_free::app_async! {
        stream: crate::stream_async;
        env: crate::env_async;
    }
}

/// The asynchronous catalogue with its lines following their `#[cfg]`.
mod gated {
    io_free::app_async! {
        #[cfg(any())]
        stream: crate::unbuilt;
        #[cfg(all())]
        env: crate::env_async;
    }
}

use tokio_like::App;

/// Polls `future` to its end with a waker that does nothing: every module
/// here is ready at its second poll.
fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let mut cx = Context::from_waker(Waker::noop());

    loop {
        if let Poll::Ready(output) = future.as_mut().poll(&mut cx) {
            return output;
        }
    }
}

fn send<F: Future + Send>(future: F) -> F {
    future
}

async fn connect<V: Yields<StreamConnect>>(io: Io<V>) -> Result<Handle, StreamError> {
    io.connect("/run/asked").await
}

async fn line<V: Yields<StreamRead>>(io: Io<V>, handle: Handle) -> Result<Vec<u8>, StreamError> {
    io.read_until(handle, |mut view| {
        let end = view.data().iter().position(|byte| *byte == b'\n')?;
        let line = view.data()[..end].to_vec();
        view.consume(end + 1);
        Some(line)
    })
    .await
}

/// The front's `EnvGet` reaches the environment module from inside the
/// boxed nested run, and its `NetOpen` the plain host.
#[test]
fn an_async_catalogue_runs_a_fronted_connect() {
    let mut app = App::new(&());
    app.modules.stream.reads = VecDeque::from([b"HELLO\n".as_slice()]);

    let session = |io: Io<tokio_like::AppVocab>| async move {
        let handle = connect(io).await?;
        let greeting = line(io, handle).await?;
        io.close(handle).await?;
        Ok::<_, StreamError>(greeting)
    };

    let greeting = block_on(send(app.run(session))).unwrap();

    assert_eq!(greeting, b"HELLO");
    assert_eq!(
        app.modules.stream.seen,
        ["open /run/target", "read 1", "close 1"]
    );
}

/// The line on answers; the line off, naming no module, is not built.
#[test]
fn an_async_catalogue_line_follows_its_cfg() {
    let mut app = gated::App::new(&());
    let target = block_on(send(app.run(|io| io.env_get("TARGET"))));
    assert_eq!(target, Some(String::from("/run/target")));
}

/// A run dropped while its read waits marks the stream: the next is
/// refused unseen by the host, until a run of its close forgets it.
#[test]
fn a_dropped_run_marks_its_stream_until_closed() {
    let mut app = App::new(&());
    let handle = block_on(app.run(connect)).unwrap();

    {
        let mut run = pin!(app.run(|io| line(io, handle)));
        let mut cx = Context::from_waker(Waker::noop());
        assert!(run.as_mut().poll(&mut cx).is_pending());
    }

    let err = block_on(app.run(|io| line(io, handle))).unwrap_err();
    assert!(matches!(err, StreamError::Refused(Refused::OutOfStep)));

    block_on(app.run(|io| io.close(handle))).unwrap();

    app.modules.stream.reads = VecDeque::from([b"BACK\n".as_slice()]);
    let back = block_on(app.run(|io| line(io, handle))).unwrap();

    assert_eq!(back, b"BACK");
    assert_eq!(
        app.modules.stream.seen,
        ["open /run/target", "close 1", "read 1"],
    );
}

/// A run over a session's buffers dropped while its read waits marks them,
/// the `App`'s own untouched: the session's next `App` is refused unseen
/// by its host, the mark living with the buffers.
#[test]
fn a_dropped_run_over_borrowed_buffers_marks_them() {
    let mut session = ReadBuffers::new(64, 1024);
    let mut app = App::new(&());
    let handle = block_on(app.with_buffers(&mut session).run(connect)).unwrap();

    {
        let mut runner = app.with_buffers(&mut session);
        let mut run = pin!(runner.run(|io| line(io, handle)));
        let mut cx = Context::from_waker(Waker::noop());
        assert!(run.as_mut().poll(&mut cx).is_pending());
    }
    assert!(session.out_of_step(handle));
    assert!(!app.buffers.out_of_step(handle));

    let mut next = App::new(&());
    let mut runner = next.with_buffers(&mut session);
    let err = block_on(send(runner.run(|io| line(io, handle)))).unwrap_err();

    assert!(matches!(err, StreamError::Refused(Refused::OutOfStep)));
    assert!(next.modules.stream.seen.is_empty());
}
