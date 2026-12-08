//! # Soundness
//!
//! The core under Miri: misuse from safe code must end in a panic, never
//! in undefined behaviour, and coroutines driven directly or through a
//! layer, with reads split in pieces, must be free of it.
//!
//! ```sh
//! cargo miri test --test soundness
//! ```

use std::{
    any::Any,
    future::{Future, poll_fn},
    panic::{self, AssertUnwindSafe},
    pin::{Pin, pin},
    str,
    task::{Context, Poll, Waker},
    thread,
};

use io_free::{
    buffer::{HostBuffers, ReadBuffer, ReadBufferFull},
    driver::{CoroutineState, Driver},
    io::Io,
    net::{connect::*, *},
    pump::{Pump, PumpState},
    vocab,
    vocab::Yields,
};

vocab! {
    App, AppYield, AppOutput {
        Read(NetRead),
        Write(NetWrite),
        Connect(NetConnect),
    }
}

vocab! {
    Wire, WireYield, WireOutput {
        Read(NetRead),
        Write(NetWrite),
        Connect(NetConnect),
    }
}

/// Polls one read request with `waker`, outside of any pump.
fn poll_read_with(waker: &Waker) {
    let mut cx = Context::from_waker(waker);
    let mut read = pin!(Io::<App>::new().read(Handle(0), |_| ()));
    let _ = read.as_mut().poll(&mut cx);
}

/// The message of a panic payload.
fn message(payload: Box<dyn Any + Send>) -> String {
    match payload.downcast::<&str>() {
        Ok(message) => message.to_string(),
        Err(payload) => *payload.downcast::<String>().unwrap(),
    }
}

/// A coroutine keeps a clone of the pump's waker and hands it out; once
/// the pump returned, its slot is gone, and polling a request with that
/// clone must not reach it.
#[test]
#[should_panic(expected = "polled outside a Driver")]
fn cloned_waker_outlives_the_pump() {
    let coroutine = pin!(poll_fn(|cx| Poll::Ready(cx.waker().clone())));
    let mut pump = Pump::<App, _, _>::new(coroutine, ReadBuffer::new(16, 16));
    let PumpState::Complete(output) = pump.resume() else {
        panic!("coroutine still running");
    };

    let waker = output;
    poll_read_with(&waker);
}

/// A coroutine builds another context over the pump's waker during the
/// poll and polls a request with it: the slot only opens to the pump's
/// own context.
#[test]
#[should_panic(expected = "polled outside a Driver")]
fn borrowed_waker_in_another_context() {
    let coroutine = pin!(poll_fn(|cx| {
        poll_read_with(cx.waker());
        Poll::Ready(())
    }));

    let mut pump = Pump::<App, _, _>::new(coroutine, ReadBuffer::new(16, 16));
    while let PumpState::Yielded { .. } = pump.resume() {}
}

/// A coroutine lends the pump's waker to two scoped threads, each polling
/// a request with it during the same poll: neither reaches the slot.
#[test]
fn borrowed_waker_shared_by_two_threads() {
    let coroutine = pin!(poll_fn(|cx| {
        let waker = cx.waker();

        thread::scope(|scope| {
            let threads: Vec<_> = (0..2)
                .map(|_| scope.spawn(|| panic::catch_unwind(|| poll_read_with(waker))))
                .collect();

            for thread in threads {
                let payload = thread.join().unwrap().unwrap_err();
                assert_eq!(message(payload), "polled outside a Driver");
            }
        });

        Poll::Ready(())
    }));

    let mut pump = Pump::<App, _, _>::new(coroutine, ReadBuffer::new(16, 16));
    while let PumpState::Yielded { .. } = pump.resume() {}
}

/// A future pending without asking anything, such as a runtime's timer:
/// the driver cannot tell when to poll it again.
#[test]
#[should_panic(expected = "pending without a request: a foreign future")]
fn foreign_future() {
    let coroutine = pin!(std::future::pending::<()>());
    let mut pump = Pump::<App, _, _>::new(coroutine, ReadBuffer::new(16, 16));
    while let PumpState::Yielded { .. } = pump.resume() {}
}

/// A request asked through another vocabulary than the pump's.
#[test]
#[should_panic(expected = "polled by another vocabulary")]
fn another_vocabulary() {
    let coroutine = pin!(Io::<Wire>::new().read(Handle(0), |_| ()));
    let mut pump = Pump::<App, _, _>::new(coroutine, ReadBuffer::new(16, 16));
    while let PumpState::Yielded { .. } = pump.resume() {}
}

/// Two requests polled within one poll: the slot holds one.
#[test]
#[should_panic(expected = "two requests in flight")]
fn two_requests_in_flight() {
    let io = Io::<App>::new();
    let mut first = pin!(io.read(Handle(0), |_| ()));
    let mut second = pin!(io.read(Handle(1), |_| ()));

    let coroutine = pin!(poll_fn(|cx| {
        let _ = first.as_mut().poll(cx);
        let _ = second.as_mut().poll(cx);
        Poll::<()>::Pending
    }));

    let mut pump = Pump::<App, _, _>::new(coroutine, ReadBuffer::new(16, 16));
    while let PumpState::Yielded { .. } = pump.resume() {}
}

/// A peek polled while a read waits in the slot: the read must not be
/// overwritten and lost while its closure still waits for its reply.
#[test]
#[should_panic(expected = "two requests in flight")]
fn peek_behind_a_request_in_flight() {
    let io = Io::<App>::new();
    let mut read = pin!(io.read(Handle(0), |_| ()));
    let mut peek = pin!(io.peek(Handle(0), |_| ()));

    let coroutine = pin!(poll_fn(|cx| {
        let _ = read.as_mut().poll(cx);
        let _ = peek.as_mut().poll(cx);
        Poll::<()>::Pending
    }));

    let mut pump = Pump::<App, _, _>::new(coroutine, ReadBuffer::new(16, 16));
    while let PumpState::Yielded { .. } = pump.resume() {}
}

/// The same with the peek-or-read of `read_until`: the read waiting in the
/// slot must not be overwritten by the peek's fallback read.
#[test]
#[should_panic(expected = "two requests in flight")]
fn peek_or_read_behind_a_request_in_flight() {
    let io = Io::<App>::new();
    let mut read = pin!(io.read(Handle(0), |_| ()));
    let mut until = pin!(io.read_until(Handle(0), |_| Some(())));

    let coroutine = pin!(poll_fn(|cx| {
        let _ = read.as_mut().poll(cx);
        let _ = until.as_mut().poll(cx);
        Poll::<()>::Pending
    }));

    let mut pump = Pump::<App, _, _>::new(coroutine, ReadBuffer::new(16, 16));
    while let PumpState::Yielded { .. } = pump.resume() {}
}

/// The host drops the pump and the coroutine while a write borrowing the
/// coroutine's data is in flight: nothing dangles.
#[test]
fn dropped_pump_mid_request() {
    let message = vec![b'x'; 64];
    let coroutine = pin!(async {
        let io = Io::<App>::new();
        let _ = io.write(Handle(0), &[&message]).await;
    });

    let mut pump = Pump::<App, _, _>::new(coroutine, ReadBuffer::new(16, 16));
    let PumpState::Yielded {
        request: AppYield::Write(params),
        answer: _,
    } = pump.resume()
    else {
        panic!("expected a write");
    };

    assert_eq!(params.bytes, message);
    drop(pump);
}

/// The coroutine completes without polling the request it was answered.
#[test]
#[should_panic(expected = "a reply was never read")]
fn reply_never_read() {
    let mut read = pin!(Io::<App>::new().read(Handle(0), |_| ()));
    let mut polls = 0;

    let coroutine = pin!(poll_fn(|cx| {
        polls += 1;
        match polls {
            1 => read.as_mut().poll(cx),
            _ => Poll::Ready(Ok(())),
        }
    }));

    let mut pump = Pump::<App, _, _>::new(coroutine, ReadBuffer::new(16, 16));
    let PumpState::Yielded { request: _, answer } = pump.resume() else {
        panic!("a read");
    };
    answer.filled(Handle(0), 0);
    while let PumpState::Yielded { .. } = pump.resume() {}
}

/// The host resumes without answering the request.
#[test]
#[should_panic(expected = "resumed without a reply")]
fn resume_without_reply() {
    let coroutine = pin!(Io::<App>::new().read(Handle(0), |_| ()));
    let mut pump = Pump::<App, _, _>::new(coroutine, ReadBuffer::new(16, 16));
    let PumpState::Yielded { request: _, answer } = pump.resume() else {
        panic!("a read");
    };
    drop(answer);
    pump.resume();
}

/// The host answers a read with the reply of a write.
#[test]
#[should_panic(expected = "reply of another kind")]
fn reply_of_another_kind() {
    let coroutine = pin!(Io::<App>::new().read(Handle(0), |_| ()));
    let mut pump = Pump::<App, _, _>::new(coroutine, ReadBuffer::new(16, 16));
    let PumpState::Yielded { request: _, answer } = pump.resume() else {
        panic!("a read");
    };
    answer.reply(AppOutput::Write(Ok(())));
    pump.resume();
}

/// A peer sending without end into a coroutine that never consumes: the
/// host's buffer refuses to grow past its limit.
#[test]
fn endless_peer_fills_the_buffer() {
    let coroutine = pin!(async {
        let io = Io::<App>::new();
        loop {
            let _ = io.read(Handle(0), |_| ()).await;
        }
    });

    let mut pump = Pump::<App, _, _>::new(coroutine, ReadBuffer::new(4, 64));
    let mut total = 0;

    let full = loop {
        let PumpState::Yielded {
            request: AppYield::Read(params),
            mut answer,
        } = pump.resume()
        else {
            panic!("expected a read");
        };

        match answer.spare(params.handle) {
            Ok(spare) => {
                let n = spare.len();
                spare.fill(b'x');
                total += n;
                answer.filled(params.handle, n);
            }
            Err(full) => break full,
        }
    };

    assert_eq!(full, ReadBufferFull(64));
    assert_eq!(total, 64);
}

/// Connects, writes `ping` as two borrowed pieces, reads up to the end of
/// the line, and returns it.
async fn ping<V>(io: Io<V>) -> String
where
    V: Yields<NetConnect> + Yields<NetWrite> + Yields<NetRead>,
{
    let handle = io
        .connect(NetEndpoint::Unix("echo".into()), NetProfile::default())
        .await
        .unwrap();
    let line = String::from("ping\n");
    let (first, second) = line.as_bytes().split_at(2);
    io.write(handle, &[first, second]).await.unwrap();

    loop {
        let line = io
            .read(handle, |mut view| {
                let data = view.data();
                let end = data.iter().position(|b| *b == b'\n')?;
                view.consume(end + 1);
                Some(String::from_utf8_lossy(&data[..end]).into_owned())
            })
            .await
            .unwrap();

        if let Some(line) = line {
            return line;
        }
    }
}

/// A layer passing every request down untouched, its inner coroutine
/// pinned by the caller, over a buffer lent for the stream's life.
async fn relay<V, F>(io: Io<V>, inner: Pin<&mut F>, buffer: &mut ReadBuffer) -> F::Output
where
    V: Yields<NetConnect> + Yields<NetWrite> + Yields<NetRead>,
    F: Future,
{
    let mut pump = Pump::<App, _, _>::new(inner, buffer);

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

/// An echo server, one byte per read.
fn echo<F: Future>(coroutine: F) -> F::Output {
    let coroutine = pin!(coroutine);
    let mut pump = Pump::<Wire, _, _>::new(coroutine, ReadBuffer::new(1, 1024));
    let mut outbox = Vec::new();

    loop {
        match pump.resume() {
            PumpState::Yielded {
                request: ask,
                answer,
            } => match ask {
                WireYield::Connect(_) => answer.reply(WireOutput::Connect(Ok(Handle(0)))),
                WireYield::Write(params) => {
                    outbox.extend_from_slice(&params.bytes);
                    answer.reply(WireOutput::Write(Ok(())));
                }
                WireYield::Read(params) => {
                    let mut answer = answer;
                    let spare = answer.spare(params.handle).unwrap();
                    let n = 1.min(outbox.len()).min(spare.len());
                    spare[..n].copy_from_slice(&outbox[..n]);
                    outbox.drain(..n);
                    answer.filled(params.handle, n);
                }
            },
            PumpState::Complete(output) => break output,
        }
    }
}

/// Borrowed writes and split reads, driven directly.
#[test]
fn coroutine_direct() {
    assert_eq!(echo(ping(Io::<Wire>::new())), "ping");
}

/// The same coroutine through a layer forwarding everything.
#[test]
fn coroutine_through_a_layer() {
    let inner = pin!(ping(Io::<App>::new()));
    let mut buffer = ReadBuffer::new(2, 1024);
    assert_eq!(echo(relay(Io::<Wire>::new(), inner, &mut buffer)), "ping");
}

/// [`ping`] holding 4 KiB across its requests.
async fn ping_heavy<V>(io: Io<V>) -> String
where
    V: Yields<NetConnect> + Yields<NetWrite> + Yields<NetRead>,
{
    let block = [b'!'; 4096];
    let line = ping(io).await;
    line + str::from_utf8(&block[..1]).unwrap()
}

/// A layer costs its own pump and forward, not a copy of its inner
/// coroutine: two layers over 4 KiB stay well under 4 KiB each.
#[test]
fn layers_do_not_copy_their_inner_coroutine() {
    let mut below = ReadBuffer::new(2, 1024);
    let mut above = ReadBuffer::new(2, 1024);
    let inner = pin!(ping_heavy(Io::<App>::new()));
    let heavy = std::mem::size_of_val(&*inner);
    let one = pin!(relay(Io::<App>::new(), inner, &mut above));
    let one_size = std::mem::size_of_val(&*one);
    let two = relay(Io::<Wire>::new(), one, &mut below);
    let two_size = std::mem::size_of_val(&two);

    assert!(heavy > 4096);
    assert!(one_size < 1024, "one layer: {one_size} bytes");
    assert!(two_size < 1024, "two layers: {two_size} bytes");
    assert_eq!(echo(two), "ping!");
}

/// A panic inside the poll leaves no slot behind: the next pump works.
#[test]
fn panic_inside_the_poll() {
    let result = panic::catch_unwind(AssertUnwindSafe(|| {
        echo(async {
            let io = Io::<Wire>::new();
            let _ = io
                .connect(NetEndpoint::Unix("x".into()), NetProfile::default())
                .await;
            panic!("inside the poll");
        })
    }));

    assert_eq!(message(result.unwrap_err()), "inside the poll");
    assert_eq!(echo(ping(Io::<Wire>::new())), "ping");
}

/// A write polled once then dropped with its buffer within the same poll,
/// the coroutine then pending on a foreign future: the host gets the bytes
/// the coroutine wrote, owned by the request, never freed memory.
#[test]
fn request_abandoned_within_its_poll() {
    let coroutine = pin!(async {
        let io = Io::<App>::new();

        {
            let buffer = vec![b'A'; 64];
            let pieces = [buffer.as_slice()];
            let mut write = pin!(io.write(Handle(0), &pieces));
            poll_fn(|cx| {
                let _ = write.as_mut().poll(cx);
                Poll::Ready(())
            })
            .await;
        }

        poll_fn(|_| Poll::<()>::Pending).await;
    });

    let mut pump = Pump::<App, _, _>::new(coroutine, ReadBuffer::new(16, 16));
    let PumpState::Yielded {
        request: AppYield::Write(params),
        answer: _,
    } = pump.resume()
    else {
        panic!("expected a write");
    };

    let other = vec![b'Q'; 64];
    assert_eq!(params.bytes, vec![b'A'; 64]);
    drop(other);
}

#[cfg(miri)]
unsafe extern "Rust" {
    fn miri_static_root(ptr: *const u8);
}

/// Tells Miri that the allocation at `ptr` is leaked on purpose: a pinned
/// future may only be leaked, never freed, without its destructor.
fn leak(ptr: *const u8) {
    #[cfg(miri)]
    // SAFETY: Miri's own hook, which only reads the address.
    unsafe {
        miri_static_root(ptr)
    };

    let _ = ptr;
}

/// A write polled once then leaked, skipping every destructor: its request
/// still owns its bytes.
#[test]
fn request_leaked_within_its_poll() {
    let coroutine = pin!(async {
        let io = Io::<App>::new();

        {
            let buffer = vec![b'A'; 64];
            let pieces = [buffer.as_slice()];
            let mut write = Box::pin(io.write(Handle(0), &pieces));
            poll_fn(|cx| {
                let _ = write.as_mut().poll(cx);
                Poll::Ready(())
            })
            .await;
            leak(&*write as *const _ as *const u8);
            std::mem::forget(write);
        }

        poll_fn(|_| Poll::<()>::Pending).await;
    });

    let mut pump = Pump::<App, _, _>::new(coroutine, ReadBuffer::new(16, 16));
    let PumpState::Yielded {
        request: AppYield::Write(params),
        answer: _,
    } = pump.resume()
    else {
        panic!("expected a write");
    };

    let other = vec![b'Q'; 64];
    assert_eq!(params.bytes, vec![b'A'; 64]);
    drop(other);
}

/// A view lent where the coroutine awaits a reply.
#[test]
#[should_panic(expected = "reply of another kind")]
fn view_lent_to_a_request() {
    let mut buffer = ReadBuffer::new(4, 4);
    let mut read = pin!(Io::<App>::new().read(Handle(0), |_| ()));
    let mut driver = Driver::<App, _>::new(read.as_mut());

    assert!(matches!(driver.resume(None), CoroutineState::Yielded(_)));
    driver.lend(buffer.view(Handle(0)));
}

/// A reply handed where the coroutine peeks.
#[test]
#[should_panic(expected = "reply of another kind")]
fn reply_handed_to_a_peek() {
    let mut peek = pin!(Io::<App>::new().peek(Handle(0), |_| ()));
    let mut driver = Driver::<App, _>::new(peek.as_mut());

    assert!(matches!(
        driver.resume(None),
        CoroutineState::Peeking(Handle(0))
    ));
    driver.resume(Some(AppOutput::Write(Ok(()))));
}

/// A peek resumed with nothing.
#[test]
#[should_panic(expected = "resumed without a reply")]
fn peek_resumed_without_a_view() {
    let mut peek = pin!(Io::<App>::new().peek(Handle(0), |_| ()));
    let mut driver = Driver::<App, _>::new(peek.as_mut());

    assert!(matches!(driver.resume(None), CoroutineState::Peeking(_)));
    driver.resume(None);
}

/// A peek-or-read resumed with neither a lent view nor the read's reply.
#[test]
#[should_panic(expected = "resumed without a reply")]
fn peek_or_read_resumed_without_a_reply() {
    let mut until = pin!(Io::<App>::new().read_until(Handle(0), |_| Some(())));
    let mut driver = Driver::<App, _>::new(until.as_mut());

    assert!(matches!(driver.resume(None), CoroutineState::PeekingOr(..)));
    driver.resume(None);
}

/// A view lent to a coroutine that completes without reading it.
#[test]
#[should_panic(expected = "a reply was never read")]
fn view_never_read() {
    let mut buffer = ReadBuffer::new(4, 4);
    let mut peek = pin!(Io::<App>::new().peek(Handle(0), |_| ()));
    let mut polls = 0;

    let mut coroutine = pin!(poll_fn(|cx| {
        polls += 1;
        match polls {
            1 => peek.as_mut().poll(cx),
            _ => Poll::Ready(()),
        }
    }));

    let mut driver = Driver::<App, _>::new(coroutine.as_mut());
    assert!(matches!(driver.resume(None), CoroutineState::Peeking(_)));
    driver.lend(buffer.view(Handle(0)));
}

/// The coroutine completes while its peek is in flight.
#[test]
#[should_panic(expected = "completed with a request in flight")]
fn completed_with_a_peek_in_flight() {
    let mut peek = pin!(Io::<App>::new().peek(Handle(0), |_| ()));

    let coroutine = pin!(poll_fn(|cx| {
        let _ = peek.as_mut().poll(cx);
        Poll::Ready(())
    }));

    let mut pump = Pump::<App, _, _>::new(coroutine, ReadBuffer::new(4, 4));
    while let PumpState::Yielded { .. } = pump.resume() {}
}

/// A coroutine completing while the peek-or-read of `read_until` is still
/// in flight.
#[test]
#[should_panic(expected = "completed with a request in flight")]
fn completed_with_a_peek_or_read_in_flight() {
    let mut until = pin!(Io::<App>::new().read_until(Handle(0), |_| Some(())));

    let coroutine = pin!(poll_fn(|cx| {
        let _ = until.as_mut().poll(cx);
        Poll::Ready(())
    }));

    let mut pump = Pump::<App, _, _>::new(coroutine, ReadBuffer::new(4, 4));
    while let PumpState::Yielded { .. } = pump.resume() {}
}

/// A reply aligned wider than any reply of `App`.
#[repr(align(64))]
pub struct Wide(u8);

/// A request answered with a [`Wide`].
pub enum WideRequest {}

impl io_free::vocab::Request for WideRequest {
    type Params = ();
    type Output<'a> = Wide;
}

vocab! {
    Big, BigYield, BigOutput {
        Wide(WideRequest),
    }
}

/// A request asked through a vocabulary whose slot is aligned wider than
/// the pump's: the slot is checked before it is read as that vocabulary's.
#[test]
#[should_panic(expected = "polled by another vocabulary")]
fn another_vocabulary_aligned_wider() {
    let coroutine = pin!(Io::<Big>::new().r#yield::<WideRequest, _, _>((), |Wide(n)| n));
    let mut pump = Pump::<App, _, _>::new(coroutine, ReadBuffer::new(16, 16));
    while let PumpState::Yielded { .. } = pump.resume() {}
}

/// Another thread reads the slot's header through the borrowed waker while
/// the driver's own context writes a request in the slot: no data race, and
/// only the driver's request reaches the host.
#[test]
fn slot_written_while_another_thread_reads_its_header() {
    let mut read = pin!(Io::<App>::new().read(Handle(7), |_| ()));

    let coroutine = pin!(poll_fn(|cx| {
        let waker = cx.waker();

        thread::scope(|scope| {
            let reader = scope.spawn(|| {
                for _ in 0..8 {
                    let polled = panic::catch_unwind(|| poll_read_with(waker));
                    assert_eq!(message(polled.unwrap_err()), "polled outside a Driver");
                }
            });

            let _ = read.as_mut().poll(cx);
            reader.join().unwrap();
        });

        Poll::<()>::Pending
    }));

    let mut pump = Pump::<App, _, _>::new(coroutine, ReadBuffer::new(16, 16));
    let PumpState::Yielded {
        request:
            AppYield::Read(NetReadParams {
                handle: Handle(7),
                timeout: None,
            }),
        answer: _,
    } = pump.resume()
    else {
        panic!("expected the driver's read");
    };
}

/// A reply of another request handed where `read_until` peeks or reads.
#[test]
#[should_panic(expected = "reply of another kind")]
fn reply_of_another_kind_handed_to_a_peek_or_read() {
    let mut until = pin!(Io::<App>::new().read_until(Handle(0), |_| None::<()>));
    let mut driver = Driver::<App, _>::new(until.as_mut());

    let CoroutineState::PeekingOr(Handle(0), read) = driver.resume(None) else {
        panic!("expected a peek or read");
    };

    assert!(matches!(
        read(Handle(0)),
        AppYield::Read(NetReadParams {
            handle: Handle(0),
            timeout: None
        })
    ));
    driver.resume(Some(AppOutput::Write(Ok(()))));
}

/// A peek or read answers to a view lent and to a read replied alike: a
/// driver may lend an empty view instead of reading.
#[test]
fn a_peek_or_read_takes_a_view_or_a_read() {
    let mut buffer = ReadBuffer::new(4, 4);
    let mut until = pin!(Io::<App>::new().read_until(Handle(0), |mut view| {
        let byte = view.data().first().copied();
        view.consume(1);
        byte
    }));
    let mut driver = Driver::<App, _>::new(until.as_mut());

    assert!(matches!(driver.resume(None), CoroutineState::PeekingOr(..)));
    let CoroutineState::Yielded(AppYield::Read(_)) = driver.lend(buffer.view(Handle(0))) else {
        panic!("expected a read");
    };

    buffer.spare(Handle(0)).unwrap()[0] = b'x';
    buffer.filled(Handle(0), 1);
    let reply = AppOutput::Read(Ok(buffer.view(Handle(0))));
    let CoroutineState::Complete(Ok(byte)) = driver.resume(Some(reply)) else {
        panic!("expected the byte");
    };

    assert_eq!(byte, b'x');
}

vocab! {
    Push, PushYield, PushOutput {
        Read(NetRead),
        Wait(io_free::net::wait::NetWait),
    }
}

/// A wait on handle 0, seeing the bytes of the wake.
fn wait_on_zero() -> impl Future<Output = Result<Vec<u8>, NetError>> {
    use io_free::net::wait::{NetWaitFor, NetWoken};

    Io::<Push>::new().wait(NetWaitFor::one(Handle(0), None), |wake| match wake.woken {
        NetWoken::Bytes { view, .. } | NetWoken::Datagram { view, .. } => view.data().to_vec(),
        _ => Vec::new(),
    })
}

/// Fills handle 0 of `buffer` with `bytes`.
fn stream(buffer: &mut ReadBuffer, bytes: &[u8]) {
    buffer.spare(Handle(0)).unwrap()[..bytes.len()].copy_from_slice(bytes);
    buffer.filled(Handle(0), bytes.len());
}

/// Unread bytes handed where the coroutine peeks.
#[test]
#[should_panic(expected = "reply of another kind")]
fn unread_bytes_handed_to_a_peek() {
    let mut buffer = ReadBuffer::new(4, 4);
    let mut peek = pin!(Io::<Push>::new().peek(Handle(0), |_| ()));
    let mut driver = Driver::<Push, _>::new(peek.as_mut());

    assert!(matches!(driver.resume(None), CoroutineState::Peeking(_)));
    driver.wake(Handle(0), buffer.view(Handle(0)));
}

/// A peek's view lent where the coroutine waits.
#[test]
#[should_panic(expected = "reply of another kind")]
fn view_lent_to_a_wait() {
    let mut buffer = ReadBuffer::new(4, 4);
    let mut wait = pin!(wait_on_zero());
    let mut driver = Driver::<Push, _>::new(wait.as_mut());

    assert!(matches!(driver.resume(None), CoroutineState::Yielded(_)));
    driver.lend(buffer.view(Handle(0)));
}

/// A wait resumed with nothing.
#[test]
#[should_panic(expected = "resumed without a reply")]
fn wait_resumed_without_a_reply() {
    let mut wait = pin!(wait_on_zero());
    let mut driver = Driver::<Push, _>::new(wait.as_mut());

    assert!(matches!(driver.resume(None), CoroutineState::Yielded(_)));
    driver.resume(None);
}

/// Unread bytes handed to a coroutine that completes without reading them.
#[test]
#[should_panic(expected = "a reply was never read")]
fn unread_bytes_never_read() {
    let mut buffer = ReadBuffer::new(4, 4);
    let mut wait = pin!(wait_on_zero());
    let mut polls = 0;

    let mut coroutine = pin!(poll_fn(|cx| {
        polls += 1;
        match polls {
            1 => wait.as_mut().poll(cx).map(|_| ()),
            _ => Poll::Ready(()),
        }
    }));

    let mut driver = Driver::<Push, _>::new(coroutine.as_mut());
    assert!(matches!(driver.resume(None), CoroutineState::Yielded(_)));
    driver.wake(Handle(0), buffer.view(Handle(0)));
}

/// A wait asked as a plain request through `Io::r#yield` takes unread bytes
/// as `Io::wait` does: the generic leaf builds the reply with the
/// request's own `wake`.
#[test]
fn a_wait_asked_through_ask_takes_unread_bytes() {
    use io_free::net::wait::{NetWait, NetWaitFor, NetWoken};

    let mut buffer = ReadBuffer::new(4, 4);
    stream(&mut buffer, b"ab");
    let wait = NetWaitFor::one(Handle(0), None);
    let coroutine = pin!(Io::<Push>::new().r#yield::<NetWait, _, _>(wait, |reply| {
        let wake = reply.unwrap();

        match wake.woken {
            NetWoken::Bytes { handle, mut view } => {
                let bytes = view.data().to_vec();
                view.consume(1);
                (wake.now, handle, bytes)
            }
            _ => panic!("not bytes"),
        }
    }));
    let mut pump = Pump::<Push, _, _>::new(coroutine, &mut buffer);
    let PumpState::Complete(output) = pump.resume() else {
        panic!("the wait reached the host");
    };
    assert_eq!(output, (None, Handle(0), b"ab".to_vec()));
    drop(pump);
    assert_eq!(buffer.view(Handle(0)).data(), b"b");
}

/// A request naming unread handles without building its reply from them.
pub enum Unwakeable {}

impl io_free::vocab::Request for Unwakeable {
    type Params = Handle;
    type Output<'a> = ();

    fn unread_handles(handle: &Handle) -> &[Handle] {
        core::slice::from_ref(handle)
    }
}

vocab! {
    Half, HalfYield, HalfOutput {
        Unwakeable(Unwakeable),
    }
}

/// The default `wake` panics, for a request overriding `unread_handles`
/// alone.
#[test]
#[should_panic(expected = "a request with unread handles must implement wake")]
fn a_request_with_unread_handles_and_no_wake() {
    let mut buffer = ReadBuffer::new(4, 4);
    stream(&mut buffer, b"ab");
    let coroutine = pin!(Io::<Half>::new().r#yield::<Unwakeable, _, _>(Handle(0), |()| ()));
    let mut pump = Pump::<Half, _, _>::new(coroutine, &mut buffer);
    while let PumpState::Yielded { .. } = pump.resume() {}
}

/// Waits answered by the pump from unread bytes, then by the host, the
/// bytes consumed a piece at a time across both, directly and through a
/// layer forwarding waits.
#[test]
fn waits_answered_from_unread_bytes_and_by_the_host() {
    use io_free::net::wait::{NetWait, NetWaitFor, NetWoken};

    async fn take_two() -> Vec<Vec<u8>> {
        let mut seen = Vec::new();

        for _ in 0..4 {
            let wait = NetWaitFor::one(Handle(0), None);
            let bytes = Io::<Push>::new().wait(wait, |wake| match wake.woken {
                NetWoken::Bytes { mut view, .. } => {
                    let bytes = view.data()[..2].to_vec();
                    view.consume(2);
                    bytes
                }
                _ => Vec::new(),
            });

            seen.push(bytes.await.unwrap());
        }

        seen
    }

    async fn layer<F: Future>(inner: Pin<&mut F>, buffer: &mut ReadBuffer) -> F::Output {
        let mut pump = Pump::<Push, _, _>::new(inner, buffer);

        loop {
            match pump.resume() {
                PumpState::Yielded {
                    request: ask,
                    answer,
                } => {
                    ask.forward(Io::<Push>::new(), answer).await;
                }
                PumpState::Complete(output) => break output,
            }
        }
    }

    let expected = [b"ab", b"cd", b"ef", b"gh"].map(|bytes| bytes.to_vec());

    for layered in [false, true] {
        let mut below = ReadBuffer::new(4, 8);
        let mut above = ReadBuffer::new(2, 2);
        let mut hosted = 0;

        let seen = {
            let inner = pin!(take_two());
            let mut outer = pin!(layer(inner, &mut above));
            let mut direct = pin!(take_two());

            let coroutine: Pin<&mut dyn Future<Output = Vec<Vec<u8>>>> = match layered {
                true => outer.as_mut(),
                false => direct.as_mut(),
            };

            let mut pump = Pump::<Push, _, _>::new(coroutine, &mut below);

            loop {
                match pump.resume() {
                    PumpState::Yielded {
                        request: ask,
                        mut answer,
                    } => {
                        assert!(<Push as Yields<NetWait>>::take(ask).is_ok());
                        hosted += 1;
                        let bytes: &[u8] = [b"abcd", b"efgh"][hosted - 1];
                        answer.spare(Handle(0)).unwrap()[..4].copy_from_slice(bytes);
                        answer.streamed(Handle(0), 4, std::time::Duration::ZERO);
                    }
                    PumpState::Complete(output) => break output,
                }
            }
        };

        assert_eq!((seen, hosted), (expected.to_vec(), 2), "layered: {layered}");
    }
}
