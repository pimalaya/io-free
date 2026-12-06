//! # Run guard
//!
//! What an async host holds across one run of a coroutine, to tell a run
//! whose future was dropped before it completed.
//!
//! A blocking host runs every coroutine to its end. An async host may drop
//! the future running one in the middle of a command (a timeout, a
//! `select`): the reply of that command is still to come, or half read in
//! a buffer outliving the [`Pump`](crate::pump::Pump), and the next command
//! on the stream would read it as its own. The host keeps a flag beside
//! its stream and arms a [`RunGuard`] over it for each run: the run after a
//! dropped one is refused with [`RunDropped`], which the host returns as a
//! lost connection.
//!
//! The guard is optional and touches neither the pump nor the driver.

use core::{error::Error, fmt};

/// An earlier run on the stream was dropped before it completed: the
/// stream is out of step, a reply of that run still on it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RunDropped;

impl fmt::Display for RunDropped {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Stream out of step after a run dropped mid-command")
    }
}

impl Error for RunDropped {}

/// Marks a stream out of step for as long as a run on it did not complete.
///
/// [`Self::arm`] sets the flag the host keeps beside its stream, and only
/// [`Self::disarm`] clears it: a guard dropped still armed, with the future
/// of the run holding it, leaves the flag set, and so does a future leaked.
/// A host that opens a new stream clears the flag itself.
///
/// ```
/// use std::{
///     future::{pending, ready},
///     pin::pin,
///     task::{Context, Poll, Waker},
/// };
///
/// use io_free::run::{RunDropped, RunGuard};
///
/// struct Client {
///     out_of_step: bool,
/// }
///
/// impl Client {
///     /// Stands for a run: `command` is the pump's loop, awaiting the
///     /// stream between two resumes.
///     async fn run<F>(&mut self, command: F) -> Result<F::Output, RunDropped>
///     where
///         F: Future,
///     {
///         let guard = RunGuard::arm(&mut self.out_of_step)?;
///         let output = command.await;
///         guard.disarm();
///         Ok(output)
///     }
/// }
///
/// let mut client = Client { out_of_step: false };
/// let mut cx = Context::from_waker(Waker::noop());
///
/// {
///     let timed_out = pin!(client.run(pending::<()>()));
///     assert!(timed_out.poll(&mut cx).is_pending());
/// }
///
/// let next = pin!(client.run(ready(())));
/// assert_eq!(next.poll(&mut cx), Poll::Ready(Err(RunDropped)));
/// ```
#[derive(Debug)]
#[must_use = "a guard dropped at once leaves the stream marked out of step"]
pub struct RunGuard<'a> {
    out_of_step: &'a mut bool,
}

impl<'a> RunGuard<'a> {
    /// Arms a guard over the host's flag when a run starts, before its
    /// first request is answered.
    ///
    /// Refused when the flag is set already: an earlier run did not
    /// complete, and this one must not start on its stream.
    pub fn arm(out_of_step: &'a mut bool) -> Result<Self, RunDropped> {
        if *out_of_step {
            return Err(RunDropped);
        }

        *out_of_step = true;
        Ok(Self { out_of_step })
    }

    /// Disarms the guard once the run completed, whatever its output: the
    /// stream is in step again.
    pub fn disarm(self) {
        *self.out_of_step = false;
    }
}
