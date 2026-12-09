//! # Environment requests
//!
//! The host's environment variables, so coroutines read none of their own.

use core::{error::Error, fmt};

use alloc::string::String;

use crate::{
    driver::Yielding,
    io::{AsIs, Io},
    vocab::{Request, Vocab, Yields},
};

/// Why an environment variable set on the host could not be read.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum EnvGetError {
    /// The value is not valid Unicode.
    NotUnicode,
}

impl fmt::Display for EnvGetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotUnicode => f.write_str("Environment variable is not valid Unicode"),
        }
    }
}

impl Error for EnvGetError {}

/// Reads one environment variable of the host: `None` when unset, an
/// [`EnvGetError`] when set to a value that is not valid Unicode.
pub enum EnvGet {}

impl Request for EnvGet {
    type Params = String;
    type Output<'a> = Result<Option<String>, EnvGetError>;
}

/// The environment request asked through [`Io`].
impl<V: Vocab> Io<V> {
    /// Reads the environment variable `name`, `None` when unset.
    ///
    /// A coroutine reading a value that is not valid Unicode as unset takes
    /// `.ok().flatten()` of the reply.
    pub fn env_get(
        self,
        name: String,
    ) -> Yielding<V, EnvGet, AsIs<Result<Option<String>, EnvGetError>>>
    where
        V: Yields<EnvGet>,
    {
        Yielding::new(name, |value| value)
    }
}

crate::slot::route!(Env: EnvGet);
