//! # Extension traits
//!
//! A small line protocol extending `Run` and `RunAsync` through
//! `run_traits!`, its commands called on a blocking and an asynchronous
//! catalogue sharing one module.

use std::{
    future::Future,
    pin::pin,
    task::{Context, Poll, Waker},
};

use io_free::{
    io::Io,
    net::connect::{NetEndpoint, NetProfile},
    run::Run,
};

/// The echo protocol: a line out, the same line back.
mod echo {
    use io_free::{
        io::Io,
        net::{
            connect::{NetEndpoint, NetProfile},
            *,
        },
    };

    /// What the echo commands ask.
    pub trait EchoIo: NetIo {}

    impl<V: NetIo> EchoIo for V {}

    /// Opens an echo session.
    pub async fn echo_open<V: EchoIo>(io: Io<V>, path: String) -> Result<Handle, NetError> {
        io.connect(NetEndpoint::Unix(path), NetProfile(0)).await
    }

    /// Sends `line`, reads it back.
    pub async fn echo_say<V: EchoIo>(
        io: Io<V>,
        handle: Handle,
        line: String,
    ) -> Result<String, NetError> {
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
        fn echo_open(path: String) -> Result<Handle, NetError> {
            echo_open(io, path)
        }

        /// Says `line` and hears it back.
        fn echo_say(handle: Handle, line: String) -> Result<String, NetError> {
            echo_say(io, handle, line)
        }
    }
}

/// A peer echoing every line, served blocking and asynchronously.
mod net_echo {
    use io_free::{
        app::{self, Serve, ServeAsync},
        buffer::HostBuffers,
        net::{
            connect::{NetConnect, NetOpen},
            *,
        },
        pump::Answer,
        slot,
        vocab::Yields,
    };

    /// The lines written and not echoed yet.
    #[derive(Default)]
    pub struct NetEcho {
        pending: Vec<u8>,
        pub opened: Vec<u32>,
    }

    impl app::Module<'_> for NetEcho {
        type Vocab = Net;
        type View = ();

        fn new((): ()) -> Self {
            Self::default()
        }
    }

    impl<V: NetIo + Yields<NetOpen>> Serve<Net, V> for NetEcho {
        fn serve<B: HostBuffers>(&mut self, ask: NetYield, mut answer: Answer<'_, V, B>) {
            match ask {
                NetYield::Connect(_) => {
                    let handle = Handle(self.opened.len() as u32 + 1);
                    self.opened.push(handle.0);
                    answer.reply(<V as Yields<NetConnect>>::reply(Ok(handle)));
                }
                NetYield::Write(params) => {
                    self.pending.extend(params.bytes);
                    answer.reply(<V as Yields<NetWrite>>::reply(Ok(())));
                }
                NetYield::Read(params) => {
                    let n = self.pending.len();
                    answer.spare(params.handle).unwrap()[..n].copy_from_slice(&self.pending);
                    self.pending.clear();
                    answer.filled(params.handle, n);
                }
                _ => panic!("unexpected stream request"),
            }
        }
    }

    impl<V: NetIo + Yields<NetOpen>> ServeAsync<Net, V> for NetEcho {
        async fn serve<B: HostBuffers>(&mut self, ask: NetYield, answer: Answer<'_, V, B>) {
            Serve::serve(self, ask, answer)
        }
    }

    /// The module the catalogues read.
    pub type Module<'a> = NetEcho;

    /// Its slot.
    pub type Slot = slot::Net;
}

mod blocking {
    io_free::app! {
        net: crate::net_echo;
    }
}

mod futures {
    io_free::app_async! {
        net: crate::net_echo;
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
    assert_eq!(app.modules.net.opened, [1]);
}

#[test]
fn a_library_command_runs_on_an_async_catalogue() {
    let mut app = futures::App::new(&());

    let handle = block_on(app.echo_open(String::from("/run/echo"))).unwrap();
    let heard = block_on(app.echo_say(handle, String::from("hello"))).unwrap();

    assert_eq!(heard, "hello");
    assert_eq!(app.modules.net.opened, [1]);
}

/// A command and the same coroutine run by hand go through the same
/// modules.
#[test]
fn a_command_runs_as_the_runner_would_run_it() {
    let mut app = blocking::App::new(&());
    let handle = app.echo_open(String::from("/run/echo")).unwrap();

    let by_hand = app.run(|io: Io<blocking::AppVocab>| async move {
        let to = NetEndpoint::Unix(String::from("/run/echo"));
        let second = io.connect(to, NetProfile(0)).await?;
        echo::echo_say(io, second, String::from("again")).await
    });

    assert_eq!(by_hand.unwrap(), "again");
    assert_eq!(app.modules.net.opened, [handle.0, 2]);
}
