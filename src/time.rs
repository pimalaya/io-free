//! # Time requests
//!
//! The host's clock, so coroutines need none of their own.

use core::time::Duration;

use thiserror::Error;

use crate::vocab::{Request, Yields};

/// The host interrupted a sleep (a cancellation, a shutdown): the coroutine
/// stops at once.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[error("sleep interrupted by the host")]
pub struct TimeInterrupted;

/// Reads the host's monotonic clock: the time since an origin of its own.
///
/// Only differences between two answers of one host mean something.
pub enum TimeNow {}

impl Request for TimeNow {
    type Ask = ();
    type Reply<'a> = Duration;
}

/// Sleeps for a duration, which the host may interrupt.
pub enum TimeSleep {}

impl Request for TimeSleep {
    type Ask = Duration;
    type Reply<'a> = Result<(), TimeInterrupted>;
}

/// Every time request: what a host with a clock answers.
pub trait TimeIo: Yields<TimeNow> + Yields<TimeSleep> {}

impl<V> TimeIo for V where V: Yields<TimeNow> + Yields<TimeSleep> {}
