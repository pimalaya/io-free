//! # Extension traits
//!
//! A small line protocol extending `Run` and `RunAsync` through
//! `run_traits!`, its commands called on a blocking and an asynchronous
//! catalogue sharing one module, and over read buffers a session keeps.

use std::{
    future::Future,
    pin::pin,
    task::{Context, Poll, Waker},
};

use io_free::{buffer::ReadBuffers, io::Io, run::Run};

use common::TestAsk;

mod common;

/// The echo protocol: a line out, the same line back.
mod echo {
    use io_free::{buffer::Handle, io::Io};

    use crate::common::{StreamError, StreamIo, TestAsk};

    /// What the echo commands ask.
    pub trait EchoIo: StreamIo {}

    impl<V: StreamIo> EchoIo for V {}

    /// Opens an echo session.
    pub async fn echo_open<V: EchoIo>(io: Io<V>, path: String) -> Result<Handle, StreamError> {
        io.connect(&path).await
    }

    /// Sends `line`, reads it back.
    pub async fn echo_say<V: EchoIo>(
        io: Io<V>,
        handle: Handle,
        line: String,
    ) -> Result<String, StreamError> {
        io.write(handle, &[line.as_bytes(), b"\n"]).await?;

        io.read_until(handle, |mut view| {
            let end = view.data().iter().position(|byte| *byte == b'\n')?;
            let line = String::from_utf8_lossy(&view.data()[..end]).into_owned();
            view.consume(end + 1);
            Some(line)
        })
        .await
    }

    io_free::run_traits! {
        /// The echo commands, run blocking.
        pub trait EchoRun;

        /// The echo commands, run as futures.
        pub trait EchoRunAsync;

        vocab: EchoIo;

        |io|

        /// Opens a session on the socket at `path`.
        fn echo_open(path: String) -> Result<Handle, StreamError> {
            echo_open(io, path)
        }

        /// Says `line` and hears it back.
        fn echo_say(handle: Handle, line: String) -> Result<String, StreamError> {
            echo_say(io, handle, line)
        }
    }
}

/// A peer echoing every line, served blocking and asynchronously.
mod stream_echo {
    use io_free::{
        app::{self, Serve, ServeAsync},
        buffer::{Handle, HostBuffers},
        pump::Answer,
        vocab::Yields,
    };

    use crate::common::{
        Stream, StreamConnect, StreamIo, StreamSlot, StreamWrite, StreamYield, TestAnswer,
    };

    /// The lines written and not echoed yet.
    #[derive(Default)]
    pub struct StreamEcho {
        pending: Vec<u8>,
        pub opened: Vec<u32>,
    }

    impl app::Module<'_> for StreamEcho {
        type Vocab = Stream;
        type View = ();

        fn new((): ()) -> Self {
            Self::default()
        }
    }

    impl<V: StreamIo> Serve<Stream, V> for StreamEcho {
        fn serve<B: HostBuffers>(&mut self, ask: StreamYield, mut answer: Answer<'_, V, B>) {
            match ask {
                StreamYield::Connect(_) => {
                    let handle = Handle(self.opened.len() as u32 + 1);
                    self.opened.push(handle.0);
                    answer.reply(<V as Yields<StreamConnect>>::reply(Ok(handle)));
                }
                StreamYield::Write(params) => {
                    self.pending.extend(params.bytes);
                    answer.reply(<V as Yields<StreamWrite>>::reply(Ok(())));
                }
                StreamYield::Read(handle) => {
                    let n = self.pending.len();
                    answer.spare(handle).unwrap()[..n].copy_from_slice(&self.pending);
                    self.pending.clear();
                    answer.filled(handle, n);
                }
                _ => panic!("unexpected stream request"),
            }
        }
    }

    impl<V: StreamIo> ServeAsync<Stream, V> for StreamEcho {
        async fn serve<B: HostBuffers>(&mut self, ask: StreamYield, answer: Answer<'_, V, B>) {
            Serve::serve(self, ask, answer)
        }
    }

    /// The module the catalogues read.
    pub type Module<'a> = StreamEcho;

    /// Its slot.
    pub type Slot = StreamSlot;
}

mod blocking {
    io_free::app! {
        stream: crate::stream_echo;
    }
}

mod futures {
    io_free::app_async! {
        stream: crate::stream_echo;
    }
}

use echo::{EchoRun, EchoRunAsync};

fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let mut cx = Context::from_waker(Waker::noop());

    loop {
        if let Poll::Ready(output) = future.as_mut().poll(&mut cx) {
            return output;
        }
    }
}

#[test]
fn a_library_command_runs_on_a_blocking_catalogue() {
    let mut app = blocking::App::new(&());

    let handle = app.echo_open(String::from("/run/echo")).unwrap();
    let heard = app.echo_say(handle, String::from("hello")).unwrap();

    assert_eq!(heard, "hello");
    assert_eq!(app.modules.stream.opened, [1]);
}

#[test]
fn a_library_command_runs_on_an_async_catalogue() {
    let mut app = futures::App::new(&());

    let handle = block_on(app.echo_open(String::from("/run/echo"))).unwrap();
    let heard = block_on(app.echo_say(handle, String::from("hello"))).unwrap();

    assert_eq!(heard, "hello");
    assert_eq!(app.modules.stream.opened, [1]);
}

/// A command and the same coroutine run by hand go through the same
/// modules.
#[test]
fn a_command_runs_as_the_runner_would_run_it() {
    let mut app = blocking::App::new(&());
    let handle = app.echo_open(String::from("/run/echo")).unwrap();

    let by_hand = app.run(|io: Io<blocking::AppVocab>| async move {
        let second = io.connect("/run/echo").await?;
        echo::echo_say(io, second, String::from("again")).await
    });

    assert_eq!(by_hand.unwrap(), "again");
    assert_eq!(app.modules.stream.opened, [handle.0, 2]);
}

/// A library's command reaches the modules over a session's buffers
/// through its blanket implementation, as on the `App` itself.
#[test]
fn a_library_command_runs_over_borrowed_buffers() {
    let mut session = ReadBuffers::new(64, 1024);
    let mut app = blocking::App::new(&());

    let path = String::from("/run/echo");
    let handle = app.with_buffers(&mut session).echo_open(path).unwrap();
    let line = String::from("hello");
    let heard = app.with_buffers(&mut session).echo_say(handle, line);

    assert_eq!(heard.unwrap(), "hello");
    assert_eq!(app.modules.stream.opened, [1]);
}

/// The same over an asynchronous catalogue.
#[test]
fn a_library_command_runs_async_over_borrowed_buffers() {
    let mut session = ReadBuffers::new(64, 1024);
    let mut app = futures::App::new(&());

    let path = String::from("/run/echo");
    let handle = block_on(app.with_buffers(&mut session).echo_open(path)).unwrap();
    let line = String::from("hello");
    let heard = block_on(app.with_buffers(&mut session).echo_say(handle, line));

    assert_eq!(heard.unwrap(), "hello");
    assert_eq!(app.modules.stream.opened, [1]);
}
