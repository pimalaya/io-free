//! # Time requests
//!
//! The host's clock, so coroutines need none of their own.

use core::{error::Error, fmt, time::Duration};

use crate::{
    driver::Yielding,
    io::{AsIs, Io},
    vocab,
    vocab::{Request, Vocab, Yields},
};

/// The host interrupted a sleep: the coroutine stops at once.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TimeInterrupted;

impl fmt::Display for TimeInterrupted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Sleep interrupted by the host")
    }
}

impl Error for TimeInterrupted {}

/// Reads the host's monotonic clock: the time since an origin of its own.
///
/// Only differences between two answers of one host mean something.
pub enum TimeNow {}

impl Request for TimeNow {
    type Params = ();
    type Output<'a> = Duration;
}

/// Sleeps for a duration, which the host may interrupt.
pub enum TimeSleep {}

impl Request for TimeSleep {
    type Params = Duration;
    type Output<'a> = Result<(), TimeInterrupted>;
}

/// Every time request: what a host with a clock answers.
pub trait TimeIo: Yields<TimeNow> + Yields<TimeSleep> {}

impl<V> TimeIo for V where V: Yields<TimeNow> + Yields<TimeSleep> {}

vocab! {
    Time, TimeYield, TimeOutput {
        Now(TimeNow),
        Sleep(TimeSleep),
    }
}

/// The time requests asked through [`Io`].
impl<V: Vocab> Io<V> {
    /// Reads the host's monotonic clock.
    pub fn now(self) -> Yielding<V, TimeNow, AsIs<Duration>>
    where
        V: Yields<TimeNow>,
    {
        Yielding::new((), |now| now)
    }

    /// Sleeps for `duration`, unless the host interrupts it.
    pub fn sleep(
        self,
        duration: Duration,
    ) -> Yielding<V, TimeSleep, AsIs<Result<(), TimeInterrupted>>>
    where
        V: Yields<TimeSleep>,
    {
        Yielding::new(duration, |reply| reply)
    }
}

crate::slot::route!(Time: TimeNow, TimeSleep);
