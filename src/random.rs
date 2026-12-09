//! # Random requests
//!
//! The host's source of random bytes, so coroutines need none of their own:
//! a nonce, a boundary or a unique name is drawn by the host.

use core::{error::Error, fmt, future::Future};

use alloc::{sync::Arc, vec::Vec};

use crate::{
    driver::Yielding,
    io::Io,
    vocab::{Request, Vocab, Yields},
};

/// Why random bytes could not be had.
///
/// A release may add a variant: match it with a wildcard arm.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum RandomError {
    /// The host has no cryptographically secure source of random bytes.
    Unavailable,
    /// The host gave another number of bytes than asked, which
    /// [`Io::random_bytes`] raises itself.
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

/// Asks a number of random bytes; replies with exactly that many, from a
/// cryptographically secure source of the host's.
///
/// A host without one answers [`RandomError::Unavailable`], never bytes from
/// a weaker one: coroutines build nonces and keys from them.
pub enum RandomBytes {}

impl Request for RandomBytes {
    type Params = usize;
    type Output<'a> = Result<Vec<u8>, RandomError>;
}

/// Every random request: what a host with a secure source answers.
pub trait RandomIo: Yields<RandomBytes> {}

impl<V> RandomIo for V where V: Yields<RandomBytes> {}

/// The random request asked through [`Io`].
impl<V: Vocab> Io<V> {
    /// Asks the host `len` random bytes, from a cryptographically secure
    /// source.
    ///
    /// Fails with [`RandomError::Length`] when the host gave another number,
    /// so a short reply never passes for the bytes asked.
    pub fn random_bytes(self, len: usize) -> impl Future<Output = Result<Vec<u8>, RandomError>>
    where
        V: Yields<RandomBytes>,
    {
        let then = move |reply: Result<Vec<u8>, RandomError>| {
            let bytes = reply?;

            match bytes.len() {
                given if given == len => Ok(bytes),
                given => Err(RandomError::Length { asked: len, given }),
            }
        };

        Yielding::<V, RandomBytes, _>::new(len, then)
    }
}

crate::slot::route!(Random: RandomBytes);
