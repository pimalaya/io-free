//! # Random bytes
//!
//! The random request: the bytes the host draws reach the coroutine, a
//! host unable to draw them says so, a reply of another length fails, and
//! the request forwards through a layer.

use std::{
    error::Error,
    future::Future,
    io,
    pin::{Pin, pin},
    time::Duration,
};

use io_free::{
    buffer::ReadBufferNone,
    forward::Forward,
    io::Io,
    pump::{Pump, PumpState},
    random::*,
    time::*,
    vocab,
};

vocab! {
    App, AppYield, AppOutput {
        Random(RandomBytes),
        Now(TimeNow),
    }
}

vocab! {
    Source, SourceYield, SourceOutput {
        Random(RandomBytes),
    }
}

/// Draws a nonce through a vocabulary bound by the capability only.
async fn nonce<V: RandomIo>(io: Io<V>, len: usize) -> Result<Vec<u8>, RandomError> {
    io.random_bytes(len).await
}

/// A host answering every random request with `reply`, given how many
/// bytes were asked, and recording those counts.
fn host<F, R>(coroutine: F, mut reply: R) -> (F::Output, Vec<usize>)
where
    F: Future,
    R: FnMut(usize) -> Result<Vec<u8>, RandomError>,
{
    let coroutine = pin!(coroutine);
    let mut pump = Pump::<Source, _, _>::new(coroutine, ReadBufferNone::default());
    let mut asked = Vec::new();

    let output = loop {
        match pump.resume() {
            PumpState::Yielded {
                request: SourceYield::Random(len),
                answer,
            } => {
                asked.push(len);
                answer.reply(SourceOutput::Random(reply(len)));
            }
            PumpState::Complete(output) => break output,
        }
    };

    (output, asked)
}

/// The bytes `len` asks of a host counting from zero.
fn counted(len: usize) -> Vec<u8> {
    (0..len as u8).collect()
}

#[test]
fn the_bytes_asked_reach_the_coroutine() {
    let coroutine = nonce(Io::<Source>::new(), 18);
    let (output, asked) = host(coroutine, |len| Ok(counted(len)));

    assert_eq!(asked, [18]);
    assert_eq!(output.unwrap(), counted(18));
}

#[test]
fn a_host_without_a_source_says_so() {
    let coroutine = nonce(Io::<Source>::new(), 18);
    let (output, asked) = host(coroutine, |_| Err(RandomError::Unavailable));

    let err = output.unwrap_err();
    assert_eq!(asked, [18]);
    assert!(matches!(err, RandomError::Unavailable));
    assert_eq!(
        err.to_string(),
        "No secure source of random bytes on the host"
    );
    assert!(err.source().is_none());
}

#[test]
fn a_failed_source_keeps_the_host_error_whole() {
    let coroutine = nonce(Io::<Source>::new(), 18);
    let (output, _) = host(coroutine, |_| {
        let err = io::Error::new(io::ErrorKind::WouldBlock, "pool not seeded");
        Err(RandomError::failed(err))
    });

    let err = output.unwrap_err();
    assert_eq!(err.to_string(), "Random bytes request failed");

    let source = err.source().unwrap().downcast_ref::<io::Error>().unwrap();
    assert_eq!(source.kind(), io::ErrorKind::WouldBlock);
    assert_eq!(source.to_string(), "pool not seeded");
}

/// A host giving fewer bytes than asked, none or more never passes for
/// the bytes asked.
#[test]
fn a_reply_of_another_length_fails() {
    for given in [4, 0, 17] {
        let coroutine = nonce(Io::<Source>::new(), 16);
        let (output, asked) = host(coroutine, |_| Ok(counted(given)));

        let err = output.unwrap_err();
        assert_eq!(asked, [16]);
        assert!(matches!(err, RandomError::Length { asked: 16, given: g } if g == given));
        assert_eq!(
            err.to_string(),
            format!("Host gave {given} random bytes for 16 asked")
        );
        assert!(err.source().is_none());
    }
}

/// A layer over `App` answering the clock itself (a frozen one) and passing
/// the random request down, `inner` pinned by the caller.
async fn frozen<F: Future>(inner: Pin<&mut F>) -> F::Output {
    let mut pump = Pump::<App, _, _>::new(inner, ReadBufferNone::default());

    loop {
        match pump.resume() {
            PumpState::Yielded {
                request: ask,
                answer,
            } => match ask {
                AppYield::Random(len) => {
                    RandomBytes::forward(Io::<Source>::new(), len, answer).await
                }
                AppYield::Now(()) => answer.reply(AppOutput::Now(Duration::from_secs(42))),
            },
            PumpState::Complete(output) => break output,
        }
    }
}

#[test]
fn the_request_forwards_through_a_layer() {
    let inner = async {
        let io = Io::<App>::new();
        let drawn = nonce(io, 8).await;
        let refused = nonce(io, 9).await;
        (drawn, refused, io.now().await)
    };

    let inner = pin!(inner);
    let coroutine = frozen(inner);

    let (output, asked) = host(coroutine, |len| match len {
        8 => Ok(counted(len)),
        _ => Err(RandomError::Unavailable),
    });

    let (drawn, refused, now) = output;
    assert_eq!(asked, [8, 9]);
    assert_eq!(drawn.unwrap(), counted(8));
    assert!(matches!(refused, Err(RandomError::Unavailable)));
    assert_eq!(now, Duration::from_secs(42));
}
