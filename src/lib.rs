#![no_std]
#![cfg_attr(docsrs, feature(doc_cfg))]

//! # io-free
//!
//! The I/O-free coroutine core the Pimalaya protocol crates (io-smtp, io-imap
//! and their siblings) are written on.
//!
//! A coroutine is a plain `async fn`: each request it awaits (read, write,
//! connect, TLS upgrade, run a program) suspends it until its host answers.
//! A [`Pump`](pump::Pump) hands each request to a host performing it with
//! its own streams (std, tokio, anything else); an application runs it on
//! its catalogue's modules, which pump it ([`app!`]).
//!
//! ## Requests and vocabularies
//!
//! A request kind ([`vocab::Request`]) names what is asked and what comes
//! back. A vocabulary ([`vocab::Vocab`]) is a sum of requests: [`vocab!`]
//! declares one alone, for io-free's groups, a layer's inner requests and
//! tests, and an application's comes with its catalogue ([`app!`]).
//!
//! A group of requests ([`net_group!`], [`fs_group!`]) embeds in a vocabulary
//! as one variant holding the group's own sum, which the host can hand to a
//! host shared by every application.
//!
//! Coroutines bound their vocabulary by the requests they need
//! ([`vocab::Yields`], or a capability trait such as [`net::NetIo`]), never
//! by a concrete vocabulary.
//!
//! Each module holds a group of requests and their [`Io`](io::Io) methods:
//! [`net`] for streams, opened in [`net::connect`] and secured in
//! [`net::tls`]; [`fs`] for files, directories and paths; [`process`],
//! [`time`], [`random`], [`env`](mod@env) and [`notify`].
//!
//! Each vocabulary a coroutine runs over compiles a copy of it. A binary
//! already driving a protocol over the protocol's vocabulary (a blocking
//! client) runs it under its own through a layer ([`forward`]): a fraction
//! of a second copy, plus a copy of each read.
//!
//! ## Applications
//!
//! An application declares its catalogue with [`app!`], one module per slot
//! ([`slot`]), and runs coroutines on the `App` it generates ([`run::Run`]);
//! [`app_async!`] does the same as futures ([`run::RunAsync`]). Each request
//! names its slot ([`slot::Route`]): any request, whoever asks it, reaches
//! the module of its slot.
//!
//! A module ([`app::Module`]) is plain Rust, built from its view of the
//! application's configuration, serving what it declares ([`app::Serve`]).
//! It may answer through a coroutine of its own nested on the same `App`: a
//! net module decides a connect's route there, then opens the stream.
//!
//! A protocol library ships its commands as extension traits over both
//! runners ([`run_traits!`]), never as a client building its own host. The
//! application sizes the read buffers ([`app::READ_LIMIT`] by default).
//!
//! ## Requests own, replies borrow
//!
//! A request owns its data, so the host may keep it: a write carries its
//! bytes in chunks of at most [`io::WRITE_CHUNK`]. A reply borrows the
//! host's buffers ([`buffer`]), which grow up to a limit the host sets, and
//! the coroutine sees it inside one closure.
//!
//! A coroutine looks at the bytes it already holds with [`Io::peek`], which
//! the pump answers unseen by the host. [`Io::read_until`] folds that peek
//! into its first read: the host sees the read only when nothing is unread.
//!
//! A pump whose vocabulary has no read request (files, a clock, programs)
//! runs over [`ReadBufferNone`](buffer::ReadBufferNone), which allocates
//! nothing.
//!
//! ## Failures, time and randomness
//!
//! A network reply is a `Result` over [`NetError`](net::NetError), a
//! filesystem one over [`FsError`](fs::FsError): the host answers a failure,
//! a timeout or an interruption instead of dropping the coroutine, its own
//! error kept whole as its source. Both may grow: match with a wildcard arm.
//!
//! The coroutine has no clock nor source of randomness: it asks the host's
//! ([`time`], [`Io::random_bytes`]), drawn from a cryptographically secure
//! source or refused with a [`RandomError`](random::RandomError).
//!
//! ## A run dropped mid-command
//!
//! A pump dropped mid-command (an async host's timeout or `select`, a
//! blocking host returning early) leaves the reply on the stream, where the
//! next command would read it as its own. So it marks the open streams its
//! run touched out of step, and every later request on one of them fails;
//! other streams, and new ones, run.
//!
//! The failure is a lost connection ([`NetOutOfStep`](net::NetOutOfStep)):
//! the session closes the stream, which clears its mark
//! ([`HostBuffers::remove`]), and opens a new one. An application closes it
//! on its `App` (`App::close`).
//!
//! ## The driver
//!
//! The slot carrying one request out and one reply in lives on the stack of
//! [`Driver::resume`](driver::Driver::resume), for that call only. Futures
//! reach it through the waker's data pointer and hold no reference to it: no
//! lock, no atomic, and they are `Send` whenever their own data is.
//!
//! Every `unsafe` of the crate lives in [`driver`]. Misuse from safe code (a
//! foreign future, a cloned waker, another thread or context, a request off
//! the vocabulary) panics.
//!
//! ## Layers
//!
//! A layer is a host written as a coroutine: it runs others in its own
//! [`Pump`](pump::Pump), answering their requests with requests of its own.
//! A request can thus be answered by a coroutine (HTTP over network
//! requests, a cipher over the wire) without its host knowing.
//!
//! The requests a layer leaves alone go down through the `forward` method
//! [`vocab!`] generates ([`forward`]). A forwarded read takes the bytes
//! unread below before reading, and a TLS upgrade is refused while any byte
//! is unread, at every level.
//!
//! A layer takes its inner coroutine pinned by its caller and hands it to its
//! pump as is, over a buffer the caller lends:
//!
//! ```rust,ignore
//! async fn layer<F: Future>(
//!     io: Io<Outer>,
//!     inner: Pin<&mut F>,
//!     buffer: &mut ReadBuffer,
//! ) -> F::Output {
//!     let mut pump = Pump::<Inner, _, _>::new(inner, buffer);
//!
//!     loop {
//!         match pump.resume() {
//!             PumpState::Yielded { request, answer } => {
//!                 request.forward(io, answer).await
//!             }
//!             PumpState::Complete(output) => break output,
//!         }
//!     }
//! }
//!
//! let mut buffer = ReadBuffer::new(8, 64);
//! let inner = pin!(session(Io::<Inner>::new()));
//! let coroutine = layer(Io::<Outer>::new(), inner, &mut buffer);
//! ```
//!
//! A layer taking `inner: F` by value holds it twice, as its argument and as
//! the local it pins (rustc gives the two no shared slot), so each level
//! doubles the future below it. A caller needing an owned future, such as a
//! spawned task, pins the inner coroutine inside its own `async` block.
//!
//! A forwarded read moves the bytes it takes below up into the layer's
//! buffer, which then holds the stream's unread bytes: like the host's, it
//! lives as long as the stream, lent to each pump. A buffer owned by a pump
//! dies with its coroutine, and the bytes it moved up with it.
//!
//! ## Push protocols
//!
//! A protocol driven by events (unsolicited datagrams, many timers, several
//! sub-protocols on one socket, as in WebRTC) runs on the same pull core,
//! one request at a time: [`net::datagram`] holds sockets keeping message
//! boundaries, [`net::wait`] the one request such a coroutine loops on.
//!
//! [`Io::wait`] ends at the first of a datagram or a stream's bytes on up
//! to [`NET_WAIT_HANDLES`] handles, a deadline on the host's clock, or a
//! notification from the application, which is no interruption.
//!
//! Each wake carries the host's clock, so the coroutine keeps its timers as
//! values and asks the wait again with its earliest deadline: nothing stays
//! in flight to cancel. A datagram reaches it whole and alone, what it
//! leaves unconsumed dropped with it.
//!
//! A stream's unread bytes end the next wait at once, answered by the pump
//! unseen by the host, so without its clock. The core names no request kind
//! for it: a request lists its handles ([`unread_handles`]) and builds its
//! reply from their bytes ([`wake`]).
//!
//! A [`NetFilter`] tells apart, as plain data, the datagrams of
//! sub-protocols sharing a socket (peer, first-byte range as in RFC 7983,
//! bytes at an offset such as a STUN transaction ID), for a host or a layer
//! to apply without running the coroutine.
//!
//! A host may keep a request and answer it later, after resuming other
//! pumps, through [`Pump::answer`], still once. A layer picks out the
//! requests it answers itself with [`Yields::take`], and a pump runs a
//! `dyn Future`, so one layer runs coroutines of several types side by side.
//!
//! [`HostBuffers::remove`]: buffer::HostBuffers::remove
//! [`Io::peek`]: io::Io::peek
//! [`Io::random_bytes`]: io::Io::random_bytes
//! [`Io::read_until`]: io::Io::read_until
//! [`Io::wait`]: io::Io::wait
//! [`NET_WAIT_HANDLES`]: net::wait::NET_WAIT_HANDLES
//! [`NetFilter`]: net::datagram::NetFilter
//! [`Pump::answer`]: pump::Pump::answer
//! [`Yields::take`]: vocab::Yields::take
//! [`unread_handles`]: vocab::Request::unread_handles
//! [`wake`]: vocab::Request::wake

extern crate alloc;

pub mod app;
pub mod buffer;
pub mod driver;
pub mod env;
pub mod forward;
pub mod fs;
pub mod io;
pub mod net;
pub mod notify;
pub mod process;
pub mod pump;
pub mod random;
pub mod run;
pub mod slot;
pub mod time;
pub mod vocab;
