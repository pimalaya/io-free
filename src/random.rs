//! # Random requests
//!
//! The host's source of random bytes, so coroutines need none of their own
//! and stay I/O-free: a nonce, a boundary or a unique name is drawn by the
//! host. Asked through [`Io::random_bytes`](crate::io::Io::random_bytes),
//! beside the [`time`](crate::time) requests.

use core::{error::Error, fmt};

use alloc::{sync::Arc, vec::Vec};

use crate::vocab::{Request, Yields};

/// Why random bytes could not be had.
///
/// A release may add a variant: match it with a wildcard arm.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum RandomError {
    /// The host has no cryptographically secure source of random bytes.
    Unavailable,
    /// The host gave another number of bytes than asked, which
    /// [`Io::random_bytes`](crate::io::Io::random_bytes) raises itself.
    Length {
        /// How many bytes the coroutine asked.
        asked: usize,
        /// How many the host gave.
        given: usize,
    },
    /// The host's own error, whole: it is this error's source.
    Failed(Arc<dyn Error + Send + Sync>),
}

impl RandomError {
    /// Wraps the host's own error, keeping its source chain.
    pub fn failed(err: impl Error + Send + Sync + 'static) -> Self {
        Self::Failed(Arc::new(err))
    }
}

impl fmt::Display for RandomError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable => f.write_str("No secure source of random bytes on the host"),
            Self::Length { asked, given } => {
                write!(f, "Host gave {given} random bytes for {asked} asked")
            }
            Self::Failed(_) => f.write_str("Random bytes request failed"),
        }
    }
}

impl Error for RandomError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Failed(err) => Some(&**err),
            _ => None,
        }
    }
}

/// Asks a number of random bytes; replies with exactly that many, drawn
/// from a cryptographically secure source of the host's.
///
/// A host without such a source answers [`RandomError::Unavailable`], never
/// bytes from a weaker one: a coroutine builds nonces and keys from them.
pub enum RandomBytes {}

impl Request for RandomBytes {
    type Params = usize;
    type Output<'a> = Result<Vec<u8>, RandomError>;
}

/// Every random request: what a host with a secure source answers.
pub trait RandomIo: Yields<RandomBytes> {}

impl<V> RandomIo for V where V: Yields<RandomBytes> {}
