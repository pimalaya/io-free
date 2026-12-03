//! # Read buffers
//!
//! The host's read buffers, lent to coroutines through views.

use core::mem;

use alloc::{vec, vec::Vec};

use thiserror::Error;

use crate::net::{Handle, ReadView};

/// The peer sent more unconsumed bytes than the host lets one stream hold.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[error("read buffer full at {0} bytes")]
pub struct ReadBufferFull(
    /// The buffer's limit, in bytes.
    pub usize,
);

/// The host's read buffers, one per stream, lent through [`ReadView`].
pub trait HostBuffers {
    /// The free space to read `handle`'s bytes into, never empty.
    ///
    /// Fails once the unread bytes reach the buffer's limit.
    fn spare(&mut self, handle: Handle) -> Result<&mut [u8], ReadBufferFull>;

    /// Records `n` bytes read into [`Self::spare`], zero meaning EOF.
    fn filled(&mut self, handle: Handle, n: usize);

    /// Lends `handle`'s unread bytes for one resume.
    fn view(&mut self, handle: Handle) -> ReadView<'_>;

    /// Drops what the last view of `handle` consumed.
    fn consume(&mut self, handle: Handle);

    /// Forgets a closed stream and its unread bytes.
    fn remove(&mut self, handle: Handle);
}

impl<B: HostBuffers + ?Sized> HostBuffers for &mut B {
    fn spare(&mut self, handle: Handle) -> Result<&mut [u8], ReadBufferFull> {
        (**self).spare(handle)
    }

    fn filled(&mut self, handle: Handle, n: usize) {
        (**self).filled(handle, n)
    }

    fn view(&mut self, handle: Handle) -> ReadView<'_> {
        (**self).view(handle)
    }

    fn consume(&mut self, handle: Handle) {
        (**self).consume(handle)
    }

    fn remove(&mut self, handle: Handle) {
        (**self).remove(handle)
    }
}

/// A read buffer for one stream, growing up to a limit.
#[derive(Debug)]
pub struct ReadBuffer {
    buf: Vec<u8>,
    limit: usize,
    start: usize,
    end: usize,
    eof: bool,
    consumed: usize,
}

impl ReadBuffer {
    /// Creates a buffer of `capacity` bytes, growing up to `limit` bytes.
    ///
    /// It doubles when unread bytes fill it; once at `limit`,
    /// [`HostBuffers::spare`] fails.
    pub fn new(capacity: usize, limit: usize) -> Self {
        let limit = limit.max(1);

        Self {
            buf: vec![0; capacity.clamp(1, limit)],
            limit,
            start: 0,
            end: 0,
            eof: false,
            consumed: 0,
        }
    }

    /// Whether every byte read was consumed.
    pub fn is_empty(&self) -> bool {
        self.start == self.end
    }
}

/// One stream only: the handle is not looked at.
impl HostBuffers for ReadBuffer {
    fn spare(&mut self, _: Handle) -> Result<&mut [u8], ReadBufferFull> {
        if self.start == self.end {
            self.start = 0;
            self.end = 0;
        } else if self.end == self.buf.len() {
            if self.start > 0 {
                self.buf.copy_within(self.start..self.end, 0);
                self.end -= self.start;
                self.start = 0;
            } else if self.buf.len() < self.limit {
                let len = self.buf.len().saturating_mul(2).min(self.limit);
                self.buf.resize(len, 0);
            } else {
                return Err(ReadBufferFull(self.limit));
            }
        }

        Ok(&mut self.buf[self.end..])
    }

    fn filled(&mut self, _: Handle, n: usize) {
        self.end += n;
        self.eof = n == 0;
    }

    fn view(&mut self, _: Handle) -> ReadView<'_> {
        ReadView::new(
            &self.buf[self.start..self.end],
            self.eof,
            &mut self.consumed,
        )
    }

    fn consume(&mut self, _: Handle) {
        self.start += mem::take(&mut self.consumed);
    }

    fn remove(&mut self, _: Handle) {
        self.start = 0;
        self.end = 0;
        self.eof = false;
        self.consumed = 0;
    }
}

/// One [`ReadBuffer`] per stream, created on first use.
#[derive(Debug)]
pub struct ReadBuffers {
    capacity: usize,
    limit: usize,
    buffers: Vec<(Handle, ReadBuffer)>,
}

impl ReadBuffers {
    /// Creates the set; each buffer grows from `capacity` to `limit` bytes.
    pub fn new(capacity: usize, limit: usize) -> Self {
        Self {
            capacity,
            limit,
            buffers: Vec::new(),
        }
    }

    fn get(&mut self, handle: Handle) -> &mut ReadBuffer {
        let i = match self.buffers.iter().position(|(h, _)| *h == handle) {
            Some(i) => i,
            None => {
                let buffer = ReadBuffer::new(self.capacity, self.limit);
                self.buffers.push((handle, buffer));
                self.buffers.len() - 1
            }
        };

        &mut self.buffers[i].1
    }
}

impl HostBuffers for ReadBuffers {
    fn spare(&mut self, handle: Handle) -> Result<&mut [u8], ReadBufferFull> {
        self.get(handle).spare(handle)
    }

    fn filled(&mut self, handle: Handle, n: usize) {
        self.get(handle).filled(handle, n)
    }

    fn view(&mut self, handle: Handle) -> ReadView<'_> {
        self.get(handle).view(handle)
    }

    fn consume(&mut self, handle: Handle) {
        self.get(handle).consume(handle)
    }

    fn remove(&mut self, handle: Handle) {
        self.buffers.retain(|(h, _)| *h != handle);
    }
}

#[cfg(test)]
mod tests {
    use crate::{buffer::*, net::Handle};

    const H: Handle = Handle(0);

    /// Fills the whole spare space, consuming nothing.
    fn fill(buffer: &mut ReadBuffer) -> Result<usize, ReadBufferFull> {
        let n = buffer.spare(H)?.len();
        buffer.filled(H, n);
        Ok(n)
    }

    #[test]
    fn unconsumed_bytes_grow_up_to_the_limit_then_fail() {
        let mut buffer = ReadBuffer::new(4, 10);

        assert_eq!(fill(&mut buffer), Ok(4));
        assert_eq!(fill(&mut buffer), Ok(4));
        assert_eq!(fill(&mut buffer), Ok(2));
        assert_eq!(fill(&mut buffer), Err(ReadBufferFull(10)));
    }

    #[test]
    fn consumed_bytes_make_room_without_growing() {
        let mut buffer = ReadBuffer::new(4, 4);
        assert_eq!(fill(&mut buffer), Ok(4));

        buffer.view(H).consume(3);
        buffer.consume(H);

        assert_eq!(fill(&mut buffer), Ok(3));
        assert_eq!(buffer.view(H).data().len(), 4);
    }

    #[test]
    fn capacity_above_the_limit_is_clamped() {
        let mut buffer = ReadBuffer::new(64, 8);
        assert_eq!(fill(&mut buffer), Ok(8));
        assert_eq!(fill(&mut buffer), Err(ReadBufferFull(8)));
    }

    #[test]
    fn buffers_fail_per_stream() {
        let mut buffers = ReadBuffers::new(2, 2);
        let n = buffers.spare(Handle(1)).unwrap().len();
        buffers.filled(Handle(1), n);

        assert_eq!(buffers.spare(Handle(1)).err(), Some(ReadBufferFull(2)));
        assert_eq!(buffers.spare(Handle(2)).map(|spare| spare.len()), Ok(2));
    }
}
