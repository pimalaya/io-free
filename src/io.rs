//! # Io token
//!
//! The vocabulary token coroutines ask through.

use core::{marker::PhantomData, mem};

use alloc::vec::Vec;

use crate::{
    driver::Ask,
    net::{Handle, NetClose, NetConnect, NetEndpoint, NetRead, NetTlsUpgrade, NetWrite, ReadView},
    process::{ProcessCommand, ProcessExec, ProcessOutput},
    vocab::{Request, Vocab, Yields},
};

/// The most bytes one write request carries.
///
/// A write is copied into requests of at most this size, so that writing a
/// large message holds a bounded copy of it at a time.
pub const WRITE_CHUNK: usize = 64 * 1024;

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
    pub fn ask<Q, F, T>(self, ask: Q::Ask, then: F) -> Ask<V, Q, F>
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
    pub fn read<F, T>(self, handle: Handle, then: F) -> Ask<V, NetRead, F>
    where
        V: Yields<NetRead>,
        F: for<'r> FnOnce(ReadView<'r>) -> T,
    {
        Ask::new(handle, then)
    }

    /// Writes every piece, in order, copied in chunks of [`WRITE_CHUNK`].
    ///
    /// Nothing is asked when the pieces hold no byte.
    pub async fn write(self, handle: Handle, pieces: &[&[u8]])
    where
        V: Yields<NetWrite>,
    {
        let total: usize = pieces.iter().map(|piece| piece.len()).sum();
        let mut chunk = Vec::with_capacity(total.min(WRITE_CHUNK));

        for piece in pieces {
            let mut piece = *piece;

            while !piece.is_empty() {
                let room = WRITE_CHUNK - chunk.len();
                let (now, rest) = piece.split_at(room.min(piece.len()));
                chunk.extend_from_slice(now);
                piece = rest;

                if chunk.len() == WRITE_CHUNK {
                    let full = mem::take(&mut chunk);
                    self.ask::<NetWrite, _, _>((handle, full), |()| ()).await;
                }
            }
        }

        if !chunk.is_empty() {
            self.ask::<NetWrite, _, _>((handle, chunk), |()| ()).await;
        }
    }

    /// Opens a stream.
    pub fn connect(self, endpoint: NetEndpoint) -> Ask<V, NetConnect, fn(Handle) -> Handle>
    where
        V: Yields<NetConnect>,
    {
        Ask::new(endpoint, |handle| handle)
    }

    /// Upgrades an open stream to TLS.
    pub fn tls_upgrade(self, handle: Handle) -> Ask<V, NetTlsUpgrade, fn(())>
    where
        V: Yields<NetTlsUpgrade>,
    {
        Ask::new(handle, |()| ())
    }

    /// Closes a stream.
    pub fn close(self, handle: Handle) -> Ask<V, NetClose, fn(())>
    where
        V: Yields<NetClose>,
    {
        Ask::new(handle, |()| ())
    }

    /// Runs a program to its end.
    pub fn exec(
        self,
        command: ProcessCommand,
    ) -> Ask<V, ProcessExec, fn(ProcessOutput) -> ProcessOutput>
    where
        V: Yields<ProcessExec>,
    {
        Ask::new(command, |output| output)
    }
}
