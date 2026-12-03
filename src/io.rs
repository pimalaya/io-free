//! # Io token
//!
//! The vocabulary token coroutines ask through.

use core::marker::PhantomData;

use crate::{
    driver::Ask,
    net::{Handle, NetClose, NetConnect, NetEndpoint, NetRead, NetTlsUpgrade, NetWrite, ReadView},
    process::{ProcessCommand, ProcessExec, ProcessOutput},
    vocab::{Request, Vocab, Yields},
};

/// A zero-sized token carrying the vocabulary, so callers infer it.
pub struct Io<V>(PhantomData<fn() -> V>);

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

impl<V: Vocab> Io<V> {
    /// Creates the token.
    pub const fn new() -> Self {
        Self(PhantomData)
    }

    /// Asks `ask`; `then` sees the reply and returns what outlives it.
    ///
    /// The reply may borrow the host's buffers, hence the closure.
    pub fn ask<'a, Q, F, T>(self, ask: Q::Ask<'a>, then: F) -> Ask<'a, V, Q, F>
    where
        V: Yields<Q>,
        Q: Request,
        F: for<'r> FnOnce(Q::Reply<'r>) -> T,
    {
        Ask::new(ask, then)
    }

    /// Asks for more bytes.
    ///
    /// `then` sees every unread byte and says how many it consumed.
    pub fn read<F, T>(self, handle: Handle, then: F) -> Ask<'static, V, NetRead, F>
    where
        V: Yields<NetRead>,
        F: for<'r> FnOnce(ReadView<'r>) -> T,
    {
        Ask::new(handle, then)
    }

    /// Writes every piece, in order.
    pub fn write<'a>(self, handle: Handle, pieces: &'a [&'a [u8]]) -> Ask<'a, V, NetWrite, fn(())>
    where
        V: Yields<NetWrite>,
    {
        Ask::new((handle, pieces), |()| ())
    }

    /// Opens a stream.
    pub fn connect<'a>(
        self,
        endpoint: NetEndpoint<'a>,
    ) -> Ask<'a, V, NetConnect, fn(Handle) -> Handle>
    where
        V: Yields<NetConnect>,
    {
        Ask::new(endpoint, |handle| handle)
    }

    /// Upgrades an open stream to TLS.
    pub fn tls_upgrade(self, handle: Handle) -> Ask<'static, V, NetTlsUpgrade, fn(())>
    where
        V: Yields<NetTlsUpgrade>,
    {
        Ask::new(handle, |()| ())
    }

    /// Closes a stream.
    pub fn close(self, handle: Handle) -> Ask<'static, V, NetClose, fn(())>
    where
        V: Yields<NetClose>,
    {
        Ask::new(handle, |()| ())
    }

    /// Runs a program to its end.
    pub fn exec<'a>(
        self,
        command: ProcessCommand<'a>,
    ) -> Ask<'a, V, ProcessExec, fn(ProcessOutput) -> ProcessOutput>
    where
        V: Yields<ProcessExec>,
    {
        Ask::new(command, |output| output)
    }
}
