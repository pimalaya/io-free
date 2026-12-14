//! # Allocations
//!
//! What the core allocates, counted per thread by a global allocator.
//!
//! No request but a write allocates, its bytes once at their final size. A
//! layer forwards without allocating, a buffer never grows past its limit,
//! and a message viewed then dropped, a wait answered from unread bytes or
//! a pump over no read buffer allocates nothing.

use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    future::Future,
    net::SocketAddr,
    pin::{Pin, pin},
    time::Duration,
};

use io_free::{
    buffer::{Handle, HostBuffers, ReadBuffer, ReadBufferFull, ReadBufferNone, ReadBuffers},
    io::Io,
    pump::{Pump, PumpState},
    vocab,
};

use common::{
    ClockNow, ClockSleep, StreamRead, StreamWait, StreamWrite, TestAnswer, TestAsk, Watch, Woken,
};

mod common;

#[global_allocator]
static GLOBAL: Counting = Counting;

const H: Handle = Handle(0);

/// Counts the allocations, reallocations and live bytes of the current
/// thread.
struct Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = ALLOCS.try_with(|n| n.set(n.get() + 1));
        grow(layout.size());
        // SAFETY: forwarded as is.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        shrink(layout.size());
        // SAFETY: forwarded as is.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let _ = REALLOCS.try_with(|n| n.set(n.get() + 1));
        shrink(layout.size());
        grow(size);
        // SAFETY: forwarded as is.
        unsafe { System.realloc(ptr, layout, size) }
    }
}

thread_local! {
    static ALLOCS: Cell<usize> = const { Cell::new(0) };
    static REALLOCS: Cell<usize> = const { Cell::new(0) };
    static LIVE: Cell<usize> = const { Cell::new(0) };
    static PEAK: Cell<usize> = const { Cell::new(0) };
}

fn grow(size: usize) {
    let _ = LIVE.try_with(|live| {
        live.set(live.get() + size);
        let _ = PEAK.try_with(|peak| peak.set(peak.get().max(live.get())));
    });
}

fn shrink(size: usize) {
    let _ = LIVE.try_with(|live| live.set(live.get().saturating_sub(size)));
}

/// What `f` did to the heap of this thread.
#[derive(Debug, PartialEq)]
struct Heap {
    allocs: usize,
    reallocs: usize,
    peak: usize,
}

fn count<T>(f: impl FnOnce() -> T) -> (T, Heap) {
    let (allocs, reallocs, live) = (ALLOCS.get(), REALLOCS.get(), LIVE.get());
    PEAK.set(live);
    let out = f();

    let heap = Heap {
        allocs: ALLOCS.get() - allocs,
        reallocs: REALLOCS.get() - reallocs,
        peak: PEAK.get() - live,
    };

    (out, heap)
}

vocab! {
    App, AppYield, AppOutput {
        Write(StreamWrite),
    }
}

/// A write as the host received it.
struct Written {
    len: usize,
    capacity: usize,
}

/// Answers every write, recording it, then drops its bytes.
fn host<F: Future>(coroutine: F, written: &mut Vec<Written>) -> F::Output {
    let coroutine = pin!(coroutine);
    let mut buffers = ReadBuffers::new(0, 0);
    let mut pump = Pump::<App, _, _>::new(coroutine, &mut buffers);

    loop {
        match pump.resume() {
            PumpState::Yielded {
                request: ask,
                answer,
            } => {
                let AppYield::Write(params) = ask;

                written.push(Written {
                    len: params.bytes.len(),
                    capacity: params.bytes.capacity(),
                });

                drop(params);
                answer.reply(AppOutput::Write(Ok(())));
            }
            PumpState::Complete(output) => break output,
        }
    }
}

/// However its bytes are split into pieces, a write allocates them once, at
/// their final size: the driver and the pump carrying the request to the
/// host add nothing.
#[test]
fn a_write_allocates_its_bytes_once() {
    let io = Io::<App>::new();
    let message = vec![b'x'; 4096 + 5];
    let mut outcomes = Vec::new();
    let mut expected = Vec::new();

    for pieces in [1, 2, 3, 7, 1000] {
        let step = message.len().div_ceil(pieces);
        let slices: Vec<&[u8]> = message.chunks(step).collect();
        let mut written = Vec::with_capacity(4);

        let (out, heap) = count(|| host(io.write(H, &slices), &mut written));
        out.unwrap();

        let sizes: Vec<(usize, usize)> = written.iter().map(|w| (w.len, w.capacity)).collect();
        outcomes.push((pieces, heap, sizes));

        let heap = Heap {
            allocs: 1,
            reallocs: 0,
            peak: message.len(),
        };

        expected.push((pieces, heap, vec![(message.len(), message.len())]));
    }

    assert_eq!(outcomes, expected);
}

vocab! {
    Every, EveryYield, EveryOutput {
        Read(StreamRead),
        Write(StreamWrite),
        Now(ClockNow),
        Sleep(ClockSleep),
    }
}

/// Answers every read with one byte, every other request at once, and
/// counts the writes.
fn answer_every<F: Future, B: HostBuffers>(
    coroutine: F,
    buffers: B,
    writes: &mut usize,
) -> F::Output {
    let coroutine = pin!(coroutine);
    let mut pump = Pump::<Every, _, _>::new(coroutine, buffers);

    loop {
        match pump.resume() {
            PumpState::Yielded {
                request: ask,
                mut answer,
            } => match ask {
                EveryYield::Read(handle) => {
                    answer.spare(handle).unwrap()[0] = b'x';
                    answer.filled(handle, 1);
                }
                EveryYield::Write(_) => {
                    *writes += 1;
                    answer.reply(EveryOutput::Write(Ok(())));
                }
                EveryYield::Now(()) => answer.reply(EveryOutput::Now(Duration::ZERO)),
                EveryYield::Sleep(_) => answer.reply(EveryOutput::Sleep(Ok(()))),
            },
            PumpState::Complete(output) => break output,
        }
    }
}

/// A layer passing every request of `inner` down untouched, its reads
/// copied into `buffer`.
async fn relay<F: Future>(io: Io<Every>, inner: Pin<&mut F>, buffer: &mut ReadBuffer) -> F::Output {
    let mut pump = Pump::<Every, _, _>::new(inner, buffer);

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
}

/// `n` rounds of every request but a write, then `writes` writes of a few
/// bytes.
async fn rounds(io: Io<Every>, n: usize, writes: usize) {
    for _ in 0..n {
        let _ = io.now().await;
        io.sleep(Duration::ZERO).await.unwrap();
        io.peek(H, |_| ()).await;
        io.read(H, |mut view| view.consume(1)).await.unwrap();
        io.read_until(H, |mut view| {
            view.consume(1);
            Some(())
        })
        .await
        .unwrap();
    }

    for _ in 0..writes {
        io.write(H, &[b"a few ", b"bytes"]).await.unwrap();
    }
}

/// The driver, the pump and the host's buffers allocate nothing per
/// request, once the buffers exist: reads, peeks and clock requests cost
/// no allocation, a write one, its bytes.
#[test]
fn no_request_but_a_write_allocates() {
    let io = Io::<Every>::new();
    let mut buffer = ReadBuffer::new(64, 64);
    let mut buffers = ReadBuffers::new(64, 64);
    let mut writes = 0;
    answer_every(rounds(io, 1, 0), &mut buffers, &mut writes);

    let ((), heap) = count(|| answer_every(rounds(io, 1000, 0), &mut buffer, &mut writes));
    assert_eq!((heap.allocs, heap.reallocs), (0, 0), "{heap:?}");

    let ((), heap) = count(|| answer_every(rounds(io, 1000, 0), &mut buffers, &mut writes));
    assert_eq!((heap.allocs, heap.reallocs), (0, 0), "{heap:?}");

    let ((), heap) = count(|| answer_every(rounds(io, 0, 1000), &mut buffer, &mut writes));
    assert_eq!((heap.allocs, heap.reallocs), (1000, 0), "{heap:?}");
    assert_eq!(writes, 1000);
}

/// A coroutine that never reads runs over no read buffer without a single
/// allocation, its pump and its peeks included.
#[test]
fn no_read_buffer_allocates_nothing() {
    let io = Io::<Every>::new();
    let mut writes = 0;

    let coroutine = async {
        let _ = io.now().await;
        io.sleep(Duration::ZERO).await.unwrap();
        io.peek(H, |view| view.data().len()).await
    };

    let (unread, heap) = count(|| answer_every(coroutine, ReadBufferNone::default(), &mut writes));
    assert_eq!(unread, 0);
    assert_eq!((heap.allocs, heap.reallocs), (0, 0), "{heap:?}");
}

/// A layer copies what it reads below into its own buffer and hands a
/// write's bytes down as they are: forwarding allocates nothing of its own.
#[test]
fn a_layer_forwards_without_allocating() {
    let io = Io::<Every>::new();
    let mut below = ReadBuffer::new(64, 64);
    let mut buffer = ReadBuffer::new(64, 64);
    let mut writes = 0;

    let ((), heap) = count(|| {
        let inner = pin!(rounds(io, 1000, 0));
        answer_every(relay(io, inner, &mut buffer), &mut below, &mut writes)
    });
    assert_eq!((heap.allocs, heap.reallocs), (0, 0), "{heap:?}");

    let ((), heap) = count(|| {
        let inner = pin!(rounds(io, 0, 1000));
        answer_every(relay(io, inner, &mut buffer), &mut below, &mut writes)
    });
    assert_eq!((heap.allocs, heap.reallocs), (1000, 0), "{heap:?}");
    assert_eq!(writes, 1000);
}

/// Fills `buffers` with bytes nobody consumes until they refuse more.
fn flood(mut buffers: impl HostBuffers) -> ReadBufferFull {
    loop {
        match buffers.spare(H) {
            Ok(spare) => {
                let n = spare.len();
                buffers.filled(H, n);
            }
            Err(err) => break err,
        }
    }
}

/// A peer filling a buffer up to its limit makes it hold its limit, never
/// the next power of two of its capacity above it.
#[test]
fn a_read_buffer_holds_no_more_than_its_limit() {
    for (capacity, limit) in [(4096, 5000), (4096, 3 * 4096), (1000, 100 * 1024)] {
        let mut buffer = ReadBuffer::new(capacity, limit);
        let (full, heap) = count(|| flood(&mut buffer));
        assert_eq!(full, ReadBufferFull(limit));
        assert!(
            capacity + heap.peak <= limit,
            "{capacity} to {limit}: {heap:?}"
        );

        let mut buffers = ReadBuffers::new(capacity, limit);
        let _ = buffers.spare(H);
        let (full, heap) = count(|| flood(&mut buffers));
        assert_eq!(full, ReadBufferFull(limit));
        assert!(
            capacity + heap.peak <= limit,
            "{capacity} to {limit}: {heap:?}"
        );
    }
}

vocab! {
    Push, PushYield, PushOutput {
        Wait(StreamWait),
    }
}

/// Waits for `n` messages, seeing the length of each.
async fn take_messages(io: Io<Push>, n: usize) -> usize {
    let mut total = 0;

    for _ in 0..n {
        let wake = io.wait(Watch::one(H), |wake| match wake.woken {
            Woken::Datagram { view, .. } => view.data().len(),
            Woken::Bytes { .. } => 0,
        });

        total += wake.await.unwrap();
    }

    total
}

/// Answers every wait with a message of 20 bytes from one peer.
fn answer_messages(
    coroutine: Pin<&mut dyn Future<Output = usize>>,
    buffer: &mut ReadBuffer,
) -> usize {
    let peer = SocketAddr::from(([192, 0, 2, 1], 3478));
    let mut pump = Pump::<Push, _, _>::new(coroutine, buffer);

    loop {
        match pump.resume() {
            PumpState::Yielded {
                request: PushYield::Wait(_),
                mut answer,
            } => {
                answer.spare(H).unwrap()[..20].fill(b'x');
                answer.received(H, peer, 20, Duration::ZERO);
            }
            PumpState::Complete(total) => break total,
        }
    }
}

/// A thousand messages, each viewed then dropped whole, allocate nothing
/// once the buffers exist, directly or through a layer copying each into
/// its own buffer.
#[test]
fn a_message_allocates_nothing() {
    let io = Io::<Push>::new();
    let mut below = ReadBuffer::new(64, 64);
    let mut above = ReadBuffer::new(64, 64);

    let (total, heap) = count(|| answer_messages(pin!(take_messages(io, 1000)), &mut below));
    assert_eq!(total, 20 * 1000);
    assert_eq!((heap.allocs, heap.reallocs), (0, 0), "{heap:?}");

    let (total, heap) = count(|| {
        let inner = pin!(take_messages(io, 1000));

        let layer = pin!(async {
            let mut pump = Pump::<Push, _, _>::new(inner, &mut above);

            loop {
                match pump.resume() {
                    PumpState::Yielded {
                        request: ask,
                        answer,
                    } => ask.forward(io, answer).await,
                    PumpState::Complete(total) => break total,
                }
            }
        });

        answer_messages(layer, &mut below)
    });
    assert_eq!(total, 20 * 1000);
    assert_eq!((heap.allocs, heap.reallocs), (0, 0), "{heap:?}");
}

/// A wait the pump answers from a stream's unread bytes allocates nothing.
#[test]
fn a_wait_on_unread_bytes_allocates_nothing() {
    let io = Io::<Push>::new();
    let mut buffer = ReadBuffer::new(4096, 4096);
    let n = buffer.spare(H).unwrap().len();
    buffer.filled(H, n);

    let ((), heap) = count(|| {
        let coroutine = pin!(async move {
            for _ in 0..n {
                let wait = io.wait(Watch::one(H), |wake| {
                    if let Woken::Bytes { mut view, .. } = wake.woken {
                        view.consume(1);
                    }
                });

                wait.await.unwrap();
            }
        });

        let mut pump = Pump::<Push, _, _>::new(coroutine, &mut buffer);
        assert!(
            matches!(pump.resume(), PumpState::Complete(_)),
            "a wait reached the host"
        );
    });

    assert_eq!((heap.allocs, heap.reallocs), (0, 0), "{heap:?}");
}

/// A clock answering from a fixed time, blocking.
mod clock {
    use std::time::Duration;

    use io_free::{
        app::{self, Serve},
        buffer::HostBuffers,
        pump::Answer,
        vocab,
        vocab::Yields,
    };

    use crate::common::{ClockNow, ClockSleep, ClockSlot};

    vocab! {
        Time, TimeYield, TimeOutput {
            Now(ClockNow),
            Sleep(ClockSleep),
        }
    }

    /// Always 42 seconds in.
    pub struct Fixed;

    impl app::Module<'_> for Fixed {
        type Vocab = Time;
        type View = ();

        fn new((): ()) -> Self {
            Self
        }
    }

    impl<V: Yields<ClockNow> + Yields<ClockSleep>> Serve<Time, V> for Fixed {
        fn serve<B: HostBuffers>(&mut self, ask: TimeYield, answer: Answer<'_, V, B>) {
            match ask {
                TimeYield::Now(()) => {
                    answer.reply(<V as Yields<ClockNow>>::reply(Duration::from_secs(42)))
                }
                TimeYield::Sleep(_) => answer.reply(<V as Yields<ClockSleep>>::reply(Ok(()))),
            }
        }
    }

    /// The module `app!` reads.
    pub type Module<'a> = Fixed;

    /// Its slot.
    pub type Slot = ClockSlot;
}

/// A stamp request, answered by a front asking the clock.
mod stamp {
    use std::{future::Future, time::Duration};

    use io_free::{
        app::{self, Serve},
        buffer::HostBuffers,
        io::Io,
        pump::Answer,
        slot::Route,
        vocab::{Request, Yields},
    };

    use crate::common::{ClockNow, TestAsk};

    /// The time a request was stamped.
    pub enum Stamp {}

    impl Request for Stamp {
        type Params = ();
        type Output<'a> = Duration;
    }

    impl Route for Stamp {
        type Slot = Stamp;
    }

    /// Serves every stamp through its front.
    pub struct Stamper;

    impl app::Module<'_> for Stamper {
        type Vocab = Stamp;
        type View = ();

        fn new((): ()) -> Self {
            Self
        }
    }

    impl<V: Yields<Stamp> + Yields<ClockNow>> Serve<Stamp, V> for Stamper {
        fn serve<B: HostBuffers>(&mut self, (): (), _: Answer<'_, V, B>) {
            panic!("a stamp reached the plain host");
        }

        fn front(
            &self,
            io: Io<V>,
            (): (),
        ) -> Result<impl Future<Output = V::Output<'static>> + use<V>, ()> {
            Ok(async move { <V as Yields<Stamp>>::reply(io.now().await) })
        }
    }

    /// The module `app!` reads.
    pub type Module<'a> = Stamper;

    /// Its slot: the request itself.
    pub type Slot = Stamp;
}

mod catalogue {
    use io_free::app;

    app! {
        time: crate::clock;
        stamp: crate::stamp;
    }
}

/// A run on a catalogue allocates nothing of its own, a nested front run
/// included: its pump lives on the stack of the dispatch.
#[test]
fn a_catalogue_run_allocates_nothing() {
    use io_free::run::Run;

    let mut app = catalogue::App::new(&());

    let (stamps, heap) = count(|| {
        app.run(|io| async move {
            let now = io.now().await;
            io.sleep(Duration::from_secs(1)).await.unwrap();
            let stamp = io.r#yield::<stamp::Stamp, _, _>((), |stamp| stamp).await;
            (now, stamp)
        })
    });

    let secs = Duration::from_secs(42);
    assert_eq!(stamps, (secs, secs));
    assert_eq!(
        heap,
        Heap {
            allocs: 0,
            reallocs: 0,
            peak: 0
        }
    );
}
