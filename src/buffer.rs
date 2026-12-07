//! # Read buffers
//!
//! The host's read buffers, lent to coroutines through views.

use core::{error::Error, fmt, mem};

use alloc::{vec, vec::Vec};

use crate::net::{Handle, ReadView};

/// The peer sent more unconsumed bytes than the host lets one stream hold.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReadBufferFull(
    /// The buffer's limit, in bytes.
    pub usize,
);

impl fmt::Display for ReadBufferFull {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Read buffer full at {} bytes", self.0)
    }
}

impl Error for ReadBufferFull {}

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

    /// Whether a run over these buffers stopped before its coroutine
    /// completed: a reply of its command may still be on the stream.
    ///
    /// A [`Pump`](crate::pump::Pump) dropped once resumed and before its
    /// coroutine completed sets it; a pump started while it is set fails
    /// every stream request of its coroutine.
    fn out_of_step(&self) -> bool;

    /// Sets or clears the out-of-step flag of the whole set.
    ///
    /// A host clears it once it gave up the stream out of step for a new
    /// one, its unread bytes removed.
    fn set_out_of_step(&mut self, out_of_step: bool);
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

    fn out_of_step(&self) -> bool {
        (**self).out_of_step()
    }

    fn set_out_of_step(&mut self, out_of_step: bool) {
        (**self).set_out_of_step(out_of_step)
    }
}

/// A read buffer for one stream, growing up to a limit.
#[derive(Debug)]
pub struct ReadBuffer {
    buf: Vec<u8>,
    capacity: usize,
    limit: usize,
    start: usize,
    end: usize,
    eof: bool,
    consumed: usize,
    out_of_step: bool,
}

impl ReadBuffer {
    /// Creates a buffer of `capacity` bytes, growing up to `limit` bytes.
    ///
    /// It doubles when unread bytes fill it, its capacity never growing past
    /// `limit` bytes; once at `limit`, [`HostBuffers::spare`] fails. It
    /// shrinks back to `capacity` once consuming leaves no more unread bytes
    /// than half of `capacity`, or once the stream is removed.
    pub fn new(capacity: usize, limit: usize) -> Self {
        let limit = limit.max(1);
        let capacity = capacity.clamp(1, limit);

        Self {
            buf: vec![0; capacity],
            capacity,
            limit,
            start: 0,
            end: 0,
            eof: false,
            consumed: 0,
            out_of_step: false,
        }
    }

    /// Whether every byte read was consumed.
    pub fn is_empty(&self) -> bool {
        self.start == self.end
    }

    /// Gives back the memory grown past the initial capacity once the
    /// unread bytes fit in half of it, moving them to the front.
    ///
    /// The half is the hysteresis: a coroutine holding about the capacity
    /// unread, consuming in small steps, would otherwise shrink the buffer
    /// at each step and grow it again at the next read. With it, each
    /// shrink is paid by at least half the capacity consumed.
    fn shrink(&mut self) {
        let unread = self.end - self.start;

        if self.buf.len() > self.capacity && unread <= self.capacity / 2 {
            self.buf.copy_within(self.start..self.end, 0);
            self.start = 0;
            self.end = unread;
            self.buf.truncate(self.capacity);
            self.buf.shrink_to_fit();
        }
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
                self.buf.reserve_exact(len - self.buf.len());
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
        self.shrink();
    }

    fn remove(&mut self, _: Handle) {
        self.start = 0;
        self.end = 0;
        self.eof = false;
        self.consumed = 0;
        self.shrink();
    }

    fn out_of_step(&self) -> bool {
        self.out_of_step
    }

    fn set_out_of_step(&mut self, out_of_step: bool) {
        self.out_of_step = out_of_step;
    }
}

/// One [`ReadBuffer`] per stream, created on first use.
///
/// One out-of-step flag covers every stream of the set: a run dropped on
/// one stream refuses runs on the others until the host clears it.
#[derive(Debug)]
pub struct ReadBuffers {
    capacity: usize,
    limit: usize,
    buffers: Vec<(Handle, ReadBuffer)>,
    out_of_step: bool,
}

impl ReadBuffers {
    /// Creates the set; each buffer grows from `capacity` to `limit` bytes.
    pub fn new(capacity: usize, limit: usize) -> Self {
        Self {
            capacity,
            limit,
            buffers: Vec::new(),
            out_of_step: false,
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

    fn out_of_step(&self) -> bool {
        self.out_of_step
    }

    fn set_out_of_step(&mut self, out_of_step: bool) {
        self.out_of_step = out_of_step;
    }
}

/// No read buffer, for a pump whose vocabulary has no read request.
///
/// It allocates nothing. A view is empty, its stream not ended, and
/// [`HostBuffers::spare`] fails with a limit of zero, so a read asked over
/// it by mistake fails as a full buffer. An end of stream a host records
/// without asking for space is kept, so that such a read ends instead of
/// being asked again for ever.
#[derive(Debug, Default)]
pub struct ReadBufferNone {
    consumed: usize,
    eof: bool,
    out_of_step: bool,
}

/// No stream: the handle is not looked at.
impl HostBuffers for ReadBufferNone {
    fn spare(&mut self, _: Handle) -> Result<&mut [u8], ReadBufferFull> {
        Err(ReadBufferFull(0))
    }

    fn filled(&mut self, _: Handle, n: usize) {
        self.eof = n == 0;
    }

    fn view(&mut self, _: Handle) -> ReadView<'_> {
        ReadView::new(&[], self.eof, &mut self.consumed)
    }

    fn consume(&mut self, _: Handle) {}

    fn remove(&mut self, _: Handle) {
        self.eof = false;
    }

    fn out_of_step(&self) -> bool {
        self.out_of_step
    }

    fn set_out_of_step(&mut self, out_of_step: bool) {
        self.out_of_step = out_of_step;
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

    /// Fills until the limit with the bytes 0, 1, 2 and so on.
    fn fill_counting(buffer: &mut ReadBuffer) {
        let mut byte = 0u8;

        while let Ok(spare) = buffer.spare(H) {
            for slot in spare.iter_mut() {
                *slot = byte;
                byte = byte.wrapping_add(1);
            }

            let n = spare.len();
            buffer.filled(H, n);
        }
    }

    #[test]
    fn a_consumed_large_reply_gives_its_memory_back() {
        let mut buffer = ReadBuffer::new(4, 64);
        fill_counting(&mut buffer);
        assert_eq!(buffer.buf.capacity(), 64);

        buffer.view(H).consume(64);
        buffer.consume(H);

        assert_eq!(buffer.buf.capacity(), 4);
        assert_eq!(fill(&mut buffer), Ok(4));
    }

    #[test]
    fn bytes_left_after_a_large_reply_survive_the_shrink() {
        let mut buffer = ReadBuffer::new(4, 64);
        fill_counting(&mut buffer);

        buffer.view(H).consume(62);
        buffer.consume(H);

        assert_eq!(buffer.buf.capacity(), 4);
        assert_eq!(buffer.view(H).data(), &[62, 63]);
        assert_eq!(fill(&mut buffer), Ok(2));
    }

    /// Unread bytes above half the capacity keep the buffer grown, so a
    /// coroutine hovering about the capacity does not shrink it at each
    /// step only to grow it again at the next read.
    #[test]
    fn a_buffer_near_its_capacity_stays_grown() {
        let mut buffer = ReadBuffer::new(4, 64);
        fill_counting(&mut buffer);

        buffer.view(H).consume(61);
        buffer.consume(H);
        assert_eq!(buffer.buf.capacity(), 64);

        buffer.view(H).consume(1);
        buffer.consume(H);
        assert_eq!(buffer.buf.capacity(), 4);
        assert_eq!(buffer.view(H).data(), &[62, 63]);
    }

    #[test]
    fn a_large_reply_still_being_read_keeps_its_memory() {
        let mut buffer = ReadBuffer::new(4, 64);
        fill_counting(&mut buffer);

        buffer.view(H).consume(32);
        buffer.consume(H);

        assert_eq!(buffer.buf.capacity(), 64);
        assert_eq!(buffer.view(H).data().first(), Some(&32));
    }

    #[test]
    fn a_closed_stream_gives_its_memory_back() {
        let mut buffer = ReadBuffer::new(4, 64);
        fill_counting(&mut buffer);

        buffer.remove(H);

        assert_eq!(buffer.buf.capacity(), 4);
        assert!(buffer.is_empty());
    }
}
