//! # Environment requests
//!
//! The host's environment variables, so coroutines read none of their own.

use alloc::string::String;

use crate::{
    driver::Yielding,
    io::{AsIs, Io},
    vocab::{Request, Vocab, Yields},
};

/// Reads one environment variable of the host, `None` when unset.
///
/// A value that is not valid Unicode reads as unset.
pub enum EnvGet {}

impl Request for EnvGet {
    type Params = String;
    type Output<'a> = Option<String>;
}

/// The environment request asked through [`Io`].
impl<V: Vocab> Io<V> {
    /// Reads the environment variable `name`, `None` when unset.
    pub fn env_get(self, name: String) -> Yielding<V, EnvGet, AsIs<Option<String>>>
    where
        V: Yields<EnvGet>,
    {
        Yielding::new(name, |value| value)
    }
}

crate::slot::route!(Env: EnvGet);
