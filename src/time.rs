//! # Time requests
//!
//! The host's clock, so coroutines need none of their own.

use core::{error::Error, fmt, time::Duration};

use crate::vocab::{Request, Yields};

/// The host interrupted a sleep (a cancellation, a shutdown): the coroutine
/// stops at once.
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
