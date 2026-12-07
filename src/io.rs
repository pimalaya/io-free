//! # Io token
//!
//! The zero-sized token coroutines ask their requests through. Each group's
//! methods live beside its requests ([`net`](crate::net), [`fs`](crate::fs),
//! [`time`](crate::time) and the others); this module holds the generic part.

use core::marker::PhantomData;

use crate::{
    driver::Yielding,
    vocab::{Request, Vocab, Yields},
};

/// The most bytes one write request carries.
///
/// A large write is copied into requests of at most this size, so it never
/// holds more than one chunk of copy at a time.
pub const WRITE_CHUNK: usize = 64 * 1024;

/// The closure of a request whose reply is handed over as is.
pub type AsIs<T> = fn(T) -> T;

/// A zero-sized token carrying the vocabulary, so callers infer it.
pub struct Io<V>(PhantomData<fn() -> V>);

impl<V: Vocab> Io<V> {
    /// Creates the token.
    pub const fn new() -> Self {
        Self(PhantomData)
    }

    /// Asks `r#yield`; `then` sees the reply and returns what outlives it.
    ///
    /// The reply may borrow the host's buffers, hence the closure.
    pub fn r#yield<Q, F, T>(self, ask: Q::Params, then: F) -> Yielding<V, Q, F>
    where
        V: Yields<Q>,
        Q: Request,
        F: for<'r> FnOnce(Q::Output<'r>) -> T,
    {
        Yielding::new(ask, then)
    }
}

impl<V> Clone for Io<V> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<V> Copy for Io<V> {}

impl<V: Vocab> Default for Io<V> {
    fn default() -> Self {
        Self::new()
    }
}
