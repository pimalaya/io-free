#![no_std]
#![cfg_attr(docsrs, feature(doc_cfg))]

//! # io-free
//!
//! The I/O-free coroutine core the Pimalaya protocol crates (io-smtp, io-imap
//! and their siblings) are written on.
//!
//! A coroutine is a plain `async fn`: each request it awaits (read, write,
//! connect, TLS upgrade, run a program) suspends it until its host answers.
//!
//! A host drives any coroutine with a [`Pump`](pump::Pump), with no async
//! runtime: it receives each request, performs it with its own streams (std,
//! tokio, anything else) and answers it.
//!
//! ## Requests and vocabularies
//!
//! A request kind ([`vocab::Request`]) names what is asked and what comes
//! back. An application declares the requests its host answers in one
//! vocabulary with [`vocab!`], so that coroutines of several protocols share
//! one host, one match and one set of streams.
//!
//! A group of requests (such as [`net_group!`] or [`fs_group!`]) embeds in a
//! vocabulary as one variant holding the group's own sum, which the host can
//! hand to a host shared by every application.
//!
//! Coroutines bound their vocabulary by the requests they need
//! ([`vocab::Yields`], or a capability trait such as [`net::NetIo`]), never by
//! a concrete vocabulary. [`net`] holds the network requests, [`fs`] the
//! filesystem ones (one path per request, shared by every filesystem crate),
//! [`process`] the program runs, [`random`] the random bytes.
//!
//! Each vocabulary a coroutine runs over compiles a copy of it, in the crate
//! that picks the vocabulary: a protocol driven over two vocabularies in one
//! binary is there twice. A binary already driving a protocol over the
//! protocol's own vocabulary (through its blocking client, say) and needing it
//! under the application's too keeps it on the protocol's vocabulary, inside a
//! layer forwarding into the application's ([`forward`]): the layer costs a
//! fraction of a second copy, plus a copy of each read. With one vocabulary
//! only, running over it directly is cheaper than a layer.
//!
//! ## Requests own, replies borrow
//!
//! A request owns its data, so the host may keep it: a write carries its bytes
//! in chunks of at most [`io::WRITE_CHUNK`]. A reply borrows the host's
//! buffers, seen by the coroutine inside one closure, and the host owns every
//! buffer ([`buffer`]), growing up to a limit it sets. A coroutine looks at the
//! bytes it already holds with [`Io::peek`](io::Io::peek), which the pump
//! answers itself, unseen by the host. [`Io::read_until`](io::Io::read_until)
//! folds that peek into its first read: the host sees the read only when
//! nothing is unread.
//!
//! A pump whose vocabulary has no read request (files, a clock, programs)
//! runs over [`ReadBufferNone`](buffer::ReadBufferNone), which allocates
//! nothing, instead of a buffer no byte ever reaches.
//!
//! ## Failures, time and randomness
//!
//! A network reply is a `Result` over [`NetError`](net::NetError): the host
//! answers an I/O failure, a timeout or an interruption to the coroutine that
//! asked, instead of dropping it, and the host's own error travels whole as the
//! error's source. A filesystem reply is a `Result` over
//! [`FsError`](fs::FsError) the same way. Both enums may grow: a consumer
//! matches them with a wildcard arm.
//!
//! The coroutine has no clock: it asks the host's ([`time`]). It has no
//! source of randomness either: it asks the host a number of bytes
//! ([`Io::random_bytes`](io::Io::random_bytes)), which the host draws from a
//! cryptographically secure source or refuses with a
//! [`RandomError`](random::RandomError).
//!
//! ## A run dropped mid-command
//!
//! A host dropping a pump in the middle of a command (an async host's
//! timeout or `select`, a blocking host returning early) leaves that
//! command's reply on the stream, where the next command would read it as
//! its own. A pump dropped once resumed and before its coroutine completed
//! marks its buffers out of step, and a pump started on buffers so marked
//! fails every stream request of its coroutine, as a lost connection
//! ([`NetOutOfStep`](net::NetOutOfStep)). The host recovers with a new
//! stream, clearing the mark
//! ([`HostBuffers::set_out_of_step`](buffer::HostBuffers::set_out_of_step)).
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
//! A request can thus be answered by a coroutine (HTTP spoken over network
//! requests, a cipher over the wire) without its host knowing.
//!
//! The requests a layer leaves alone go down through the `forward` method
//! [`vocab!`] generates ([`forward`]). A forwarded read takes the bytes
//! already unread below before reading, and a TLS upgrade is refused while
//! any byte is unread, at every level.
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
//!             PumpState::Yielded { request, answer } => request.forward(io, answer).await,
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
//! buffer, so that buffer holds the stream's unread bytes: like the host's,
//! it lives as long as the stream, lent to each pump with `&mut`. A buffer
//! owned by a pump dies with its coroutine, and the bytes it moved up with
//! it.
//!
//! ## Push protocols
//!
//! A protocol driven by events (unsolicited datagrams, many timers, several
//! sub-protocols on one socket, as in WebRTC) runs on the same pull core,
//! one request at a time. [`datagram`] holds sockets keeping message
//! boundaries and the one request such a coroutine loops on:
//! [`Io::wait`](io::Io::wait) ends at the first of a datagram or a stream's
//! bytes on up to [`NET_WAIT_HANDLES`](datagram::NET_WAIT_HANDLES) handles,
//! a deadline on the host's clock, or a notification from the application,
//! which is no interruption.
//!
//! Each wake the host answers carries its clock, so the coroutine keeps its
//! timers as values and asks the wait again after every wake, with its
//! earliest deadline: nothing stays in flight to cancel, and no clock
//! request is needed per datagram. A datagram reaches the coroutine whole
//! and alone, what it leaves unconsumed dropped with it. A stream's unread
//! bytes end the next wait at once: the pump answers it, as it answers a
//! peek, unseen by the host and so without its clock. The core names no
//! request kind for it: a request opts in by naming its handles
//! ([`Request::unread_handles`](vocab::Request::unread_handles)) and
//! building its reply from their bytes
//! ([`Request::wake`](vocab::Request::wake)). A
//! [`NetFilter`](datagram::NetFilter) tells apart, as plain data, the
//! datagrams of sub-protocols sharing a socket (peer, first-byte range as
//! in RFC 7983, bytes at an offset such as a STUN transaction ID), for a
//! host or a layer to apply without running the coroutine.
//!
//! A host may keep a request and answer it later, after resuming other
//! pumps, through [`Pump::answer`](pump::Pump::answer), still once. A layer
//! picks out the requests it answers itself with
//! [`Yields::take`](vocab::Yields::take), and a pump runs a `dyn Future`,
//! so that one layer runs coroutines of several types side by side.

extern crate alloc;

pub mod buffer;
pub mod datagram;
pub mod driver;
pub mod forward;
pub mod fs;
pub mod io;
pub mod net;
pub mod process;
pub mod pump;
pub mod random;
pub mod time;
pub mod vocab;
