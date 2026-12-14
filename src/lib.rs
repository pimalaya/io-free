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
//! io-free defines no request. Each domain is a crate of its own (io-net,
//! io-fs, io-time, io-env, io-process, io-random, io-notify), and each host
//! one more per domain and runtime (io-net-std, ...): this crate holds what
//! they plug into.
//!
//! ## Requests and vocabularies
//!
//! A request kind ([`vocab::Request`]) names what is asked and what comes
//! back. A vocabulary ([`vocab::Vocab`]) is a sum of requests: [`vocab!`]
//! declares one alone, for a domain's groups, a layer's inner requests and
//! tests, and an application's comes with its catalogue ([`app!`]).
//!
//! A group of requests (io-net's `net_group!`, say) embeds in a vocabulary
//! as one variant holding the group's own sum, which the host can hand to a
//! host shared by every application.
//!
//! Coroutines bound their vocabulary by the requests they need
//! ([`vocab::Yields`], or a capability trait such as io-net's `NetIo`),
//! never by a concrete vocabulary. A domain crate adds its methods to
//! [`Io`](io::Io) as a trait (io-net's `NetAsk`), and its host side to
//! [`Answer`](pump::Answer) (io-net's `NetAnswer`).
//!
//! A request plugs into the core through a few hooks: a failure built from
//! its error ([`vocab::Fallible`]), a read answered by lending a stream's
//! bytes ([`vocab::Lend`]), the streams it touches, closes or reads unread
//! bytes from, and its refusal ([`vocab::Request`]).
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
//! An application holds one `App` for as long as its sessions. A module
//! borrowing a resource for one call (a binding's transport lent for one
//! native call) forces an `App` per call: the session keeps the read
//! buffers, and runs each call's `App` over them (`App::with_buffers`).
//!
//! ## Requests own, replies borrow
//!
//! A request owns its data, so the host may keep it. A reply borrows the
//! host's buffers ([`buffer`]), one per stream ([`buffer::Handle`]), which
//! grow up to a limit the host sets, and the coroutine sees it inside one
//! closure ([`buffer::ReadView`]).
//!
//! A coroutine looks at the bytes it already holds with [`Io::peek`], which
//! the pump answers unseen by the host. A peek-or-read
//! ([`PeekOrRead`](driver::PeekOrRead)) folds that peek into its first read:
//! the host sees the read only when nothing is unread.
//!
//! A pump whose vocabulary has no read request (files, a clock, programs)
//! runs over [`ReadBufferNone`](buffer::ReadBufferNone), which allocates
//! nothing.
//!
//! ## A run dropped mid-command
//!
//! A pump dropped mid-command (an async host's timeout or `select`, a
//! blocking host returning early) leaves the reply on the stream, where the
//! next command would read it as its own. So it marks the open streams its
//! run touched out of step, and every later request on one of them is
//! refused ([`Refused`](pump::Refused)); other streams, and new ones, run.
//!
//! The refusal reads as a lost connection: the session closes the stream,
//! and opens a new one. A close makes the pump forget the stream's buffer
//! and mark as it hands it out, whatever the host answers.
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
//! [`vocab!`] generates ([`forward`]). A domain crate writes the forward of
//! its reads with [`forward::copy`]: io-net's takes the bytes unread below
//! before reading, and refuses a TLS upgrade while any byte is unread, at
//! every level. A close needs nothing: each level's pump forgets the
//! stream as it hands the close out.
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
//! A host may keep a request and answer it later, after resuming other
//! pumps, through [`Pump::answer`], still once. A layer picks out the
//! requests it answers itself with [`Yields::take`], and a pump runs a
//! `dyn Future`, so one layer runs coroutines of several types side by side.
//!
//! [`Io::peek`]: io::Io::peek
//! [`Pump::answer`]: pump::Pump::answer
//! [`Yields::take`]: vocab::Yields::take

extern crate alloc;

pub mod app;
pub mod buffer;
pub mod driver;
pub mod forward;
pub mod io;
pub mod pump;
pub mod run;
pub mod slot;
pub mod vocab;
