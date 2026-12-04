//! What a write allocates, counted per thread by a global allocator: each
//! chunk once, at its final size, one chunk live at a time.

use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    future::Future,
    pin::pin,
};

use pimalaya_coroutine::{
    buffer::ReadBuffers,
    io::{Io, WRITE_CHUNK},
    net::*,
    pump::Pump,
    vocab,
};

/// Counts the allocations, reallocations and live bytes of the current
/// thread.
struct Counting;

thread_local! {
    static ALLOCS: Cell<usize> = const { Cell::new(0) };
    static REALLOCS: Cell<usize> = const { Cell::new(0) };
    static LIVE: Cell<usize> = const { Cell::new(0) };
    static PEAK: Cell<usize> = const { Cell::new(0) };
}

fn grow(size: usize) {
    let _ = LIVE.try_with(|live| {
        live.set(live.get() + size);
        let _ = PEAK.try_with(|peak| peak.set(peak.get().max(live.get())));
    });
}

fn shrink(size: usize) {
    let _ = LIVE.try_with(|live| live.set(live.get().saturating_sub(size)));
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = ALLOCS.try_with(|n| n.set(n.get() + 1));
        grow(layout.size());
        // SAFETY: forwarded as is.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        shrink(layout.size());
        // SAFETY: forwarded as is.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let _ = REALLOCS.try_with(|n| n.set(n.get() + 1));
        shrink(layout.size());
        grow(size);
        // SAFETY: forwarded as is.
        unsafe { System.realloc(ptr, layout, size) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

/// What `f` did to the heap of this thread.
#[derive(Debug, PartialEq)]
struct Heap {
    allocs: usize,
    reallocs: usize,
    peak: usize,
}

fn count<T>(f: impl FnOnce() -> T) -> (T, Heap) {
    let (allocs, reallocs, live) = (ALLOCS.get(), REALLOCS.get(), LIVE.get());
    PEAK.set(live);
    let out = f();

    let heap = Heap {
        allocs: ALLOCS.get() - allocs,
        reallocs: REALLOCS.get() - reallocs,
        peak: PEAK.get() - live,
    };

    (out, heap)
}

vocab! {
    App, AppYield, AppReply {
        Write(NetWrite),
    }
}

const H: Handle = Handle(0);

/// A write as the host received it.
struct Written {
    len: usize,
    capacity: usize,
    ptr: usize,
}

/// Answers every write, recording it, then drops its bytes.
fn host<F: Future>(coroutine: F, written: &mut Vec<Written>) -> F::Output {
    let coroutine = pin!(coroutine);
    let mut buffers = ReadBuffers::new(0, 0);
    let mut pump = Pump::<App, _, _>::new(coroutine, &mut buffers);

    while let Some((ask, answer)) = pump.resume() {
        let AppYield::Write((_, bytes)) = ask;

        written.push(Written {
            len: bytes.len(),
            capacity: bytes.capacity(),
            ptr: bytes.as_ptr() as usize,
        });

        drop(bytes);
        answer.reply(AppReply::Write(Ok(())));
    }

    pump.output()
}

/// However the bytes are split into pieces, each chunk is allocated once at
/// its final size, and only one chunk is live at a time.
#[test]
fn a_write_allocates_each_chunk_once() {
    let io = Io::<App>::new();
    let message = vec![b'x'; 16 * WRITE_CHUNK + 5];
    let mut chunks = vec![WRITE_CHUNK; 16];
    chunks.push(5);

    let mut outcomes = Vec::new();
    let mut expected = Vec::new();

    for pieces in [1, 2, 3, 7, 1000] {
        let step = message.len().div_ceil(pieces);
        let slices: Vec<&[u8]> = message.chunks(step).collect();
        let mut written = Vec::with_capacity(32);

        let (out, heap) = count(|| host(io.write(H, &slices), &mut written));
        out.unwrap();

        let lens: Vec<usize> = written.iter().map(|w| w.len).collect();
        assert_eq!(lens, chunks, "{pieces} pieces");

        let oversized = written.iter().filter(|w| w.capacity != w.len).count();
        outcomes.push((pieces, heap, oversized));

        let heap = Heap {
            allocs: 17,
            reallocs: 0,
            peak: WRITE_CHUNK,
        };

        expected.push((pieces, heap, 0));
    }

    assert_eq!(outcomes, expected);
}

/// A buffer of at most one chunk reaches the host as it is, a larger one
/// in chunks.
#[test]
fn an_owned_write_hands_its_buffer_over() {
    let io = Io::<App>::new();

    for len in [0, 6, WRITE_CHUNK] {
        let bytes = vec![b'x'; len];
        let ptr = bytes.as_ptr() as usize;
        let mut written = Vec::with_capacity(4);

        let (out, heap) = count(|| host(io.write_owned(H, bytes), &mut written));
        out.unwrap();

        assert_eq!(heap.allocs + heap.reallocs, 0, "{len} bytes");

        match written.as_slice() {
            [] => assert_eq!(len, 0),
            [w] => assert_eq!((w.len, w.ptr), (len, ptr), "{len} bytes"),
            _ => panic!("{len} bytes written in {} requests", written.len()),
        }
    }

    let bytes = vec![b'x'; 2 * WRITE_CHUNK + 1];
    let mut written = Vec::with_capacity(4);

    let (out, heap) = count(|| host(io.write_owned(H, bytes), &mut written));
    out.unwrap();

    let lens: Vec<usize> = written.iter().map(|w| w.len).collect();
    assert_eq!(lens, [WRITE_CHUNK, WRITE_CHUNK, 1]);
    assert_eq!((heap.allocs, heap.reallocs), (3, 0));
}
