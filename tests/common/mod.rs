//! # Test requests
//!
//! The requests the core's tests run on, defined here as a request crate of
//! its own defines them: io-free knows none. A stream domain (connect, open,
//! read, write, upgrade, close, wait) in a group embedded from this crate, a
//! clock, an environment and a notification sink, each routed to its slot,
//! asked through [`TestAsk`] and answered through [`TestAnswer`].

#![allow(dead_code)]

use std::{error::Error, fmt, future::Future, net::SocketAddr, slice, sync::Arc, time::Duration};

use io_free::{
    buffer::{Handle, HostBuffers, ReadBufferFull, ReadView},
    driver::{PeekOrRead, Yielding},
    forward::{Forward, copy, owned},
    io::Io,
    pump::{Answer, Refused, Viewed},
    slot::Route,
    vocab,
    vocab::{Fallible, Lend, Request, Vocab, Yields},
};

/// Why a stream request failed.
#[derive(Clone, Debug)]
pub enum StreamError {
    /// A deadline of the host passed.
    TimedOut,
    /// The host interrupted the request.
    Interrupted,
    /// The stream's read buffer reached its limit.
    BufferFull(ReadBufferFull),
    /// The stream ended before the read completed.
    Eof,
    /// The pump refused the request, unseen by the host.
    Refused(Refused),
    /// An upgrade asked while the stream held this many unread bytes.
    Unread(usize),
    /// The host's own error, whole.
    Failed(Arc<dyn Error + Send + Sync>),
}

impl StreamError {
    /// Wraps the host's own error.
    pub fn failed(err: impl Error + Send + Sync + 'static) -> Self {
        Self::Failed(Arc::new(err))
    }
}

impl fmt::Display for StreamError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TimedOut => f.write_str("Stream request timed out"),
            Self::Interrupted => f.write_str("Stream request interrupted"),
            Self::BufferFull(_) => f.write_str("Stream read buffer full"),
            Self::Eof => f.write_str("Stream ended before the read completed"),
            Self::Refused(why) => write!(f, "Stream request refused: {why:?}"),
            Self::Unread(n) => write!(f, "Upgrade refused: {n} bytes unread"),
            Self::Failed(_) => f.write_str("Stream request failed"),
        }
    }
}

impl Error for StreamError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::BufferFull(err) => Some(err),
            Self::Failed(err) => Some(&**err),
            _ => None,
        }
    }
}

impl From<ReadBufferFull> for StreamError {
    fn from(err: ReadBufferFull) -> Self {
        Self::BufferFull(err)
    }
}

/// The slot of every stream request.
pub enum StreamSlot {}

/// Opens a stream as the application decides; fronted by a module.
pub enum StreamConnect {}

impl Request for StreamConnect {
    type Params = String;
    type Output<'a> = Result<Handle, StreamError>;
}

/// Opens a stream to the endpoint itself, what a front asks.
pub enum StreamOpen {}

impl Request for StreamOpen {
    type Params = String;
    type Output<'a> = Result<Handle, StreamError>;
}

/// Reads more bytes of a stream; lends every unread one.
pub enum StreamRead {}

impl Request for StreamRead {
    type Params = Handle;
    type Output<'a> = Result<ReadView<'a>, StreamError>;

    fn handles(ask: &Handle) -> &[Handle] {
        slice::from_ref(ask)
    }

    fn refuse<'a>(why: Refused) -> Option<Self::Output<'a>> {
        Some(Err(StreamError::Refused(why)))
    }
}

impl Lend for StreamRead {
    fn ask(handle: Handle) -> Handle {
        handle
    }

    fn reply<'a>(view: ReadView<'a>) -> Self::Output<'a> {
        Ok(view)
    }

    fn view<'a>(reply: Self::Output<'a>) -> Result<ReadView<'a>, StreamError> {
        reply
    }
}

/// What [`StreamWrite`] asks.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WriteParams {
    /// The stream to write.
    pub handle: Handle,
    /// The bytes, owned by the request.
    pub bytes: Vec<u8>,
}

/// Writes bytes the request owns, in one request.
pub enum StreamWrite {}

impl Request for StreamWrite {
    type Params = WriteParams;
    type Output<'a> = Result<(), StreamError>;

    fn handles(ask: &WriteParams) -> &[Handle] {
        slice::from_ref(&ask.handle)
    }

    fn refuse<'a>(why: Refused) -> Option<Self::Output<'a>> {
        Some(Err(StreamError::Refused(why)))
    }
}

/// What [`StreamUpgrade`] asks.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UpgradeParams {
    /// The stream to upgrade.
    pub handle: Handle,
    /// The name the peer is checked against.
    pub host: String,
}

/// Upgrades a stream, refused while it holds unread bytes.
pub enum StreamUpgrade {}

impl Request for StreamUpgrade {
    type Params = UpgradeParams;
    type Output<'a> = Result<(), StreamError>;

    fn handles(ask: &UpgradeParams) -> &[Handle] {
        slice::from_ref(&ask.handle)
    }

    fn refuse<'a>(why: Refused) -> Option<Self::Output<'a>> {
        Some(Err(StreamError::Refused(why)))
    }
}

/// Closes a stream: the pump forgets its buffer as it hands it out.
pub enum StreamClose {}

impl Request for StreamClose {
    type Params = Handle;
    type Output<'a> = Result<(), StreamError>;

    fn closes(ask: &Handle) -> Option<Handle> {
        Some(*ask)
    }
}

/// The most handles one wait watches.
pub const WATCH_HANDLES: usize = 4;

/// The handles a wait watches, inline.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Watch {
    len: u8,
    handles: [Handle; WATCH_HANDLES],
}

impl Watch {
    /// Watches `handles`, at most [`WATCH_HANDLES`].
    pub fn of(handles: &[Handle]) -> Self {
        let mut watch = Self {
            len: handles.len() as u8,
            handles: [Handle(0); WATCH_HANDLES],
        };

        watch.handles[..handles.len()].copy_from_slice(handles);
        watch
    }

    /// Watches one handle.
    pub fn one(handle: Handle) -> Self {
        Self::of(&[handle])
    }

    /// The watched handles.
    pub fn as_slice(&self) -> &[Handle] {
        &self.handles[..self.len as usize]
    }
}

/// What ended a wait.
pub enum Woken<'a> {
    /// Bytes on a stream, every unread one; what is left stays unread.
    Bytes {
        /// The stream.
        handle: Handle,
        /// The unread bytes.
        view: ReadView<'a>,
    },
    /// One message from a peer, whole; what is left is dropped.
    Datagram {
        /// The socket.
        handle: Handle,
        /// The peer.
        from: SocketAddr,
        /// The message.
        view: ReadView<'a>,
    },
}

/// A wake and the host's clock, `None` when the pump answered.
pub struct Wake<'a> {
    /// The host's clock at the wake.
    pub now: Option<Duration>,
    /// What ended the wait.
    pub woken: Woken<'a>,
}

/// Waits for bytes or a message on any watched handle.
pub enum StreamWait {}

impl Request for StreamWait {
    type Params = Watch;
    type Output<'a> = Result<Wake<'a>, StreamError>;

    fn unread_handles(ask: &Watch) -> &[Handle] {
        ask.as_slice()
    }

    fn wake<'a>(handle: Handle, view: ReadView<'a>) -> Self::Output<'a> {
        Ok(Wake {
            now: None,
            woken: Woken::Bytes { handle, view },
        })
    }

    fn handles(ask: &Watch) -> &[Handle] {
        ask.as_slice()
    }

    fn refuse<'a>(why: Refused) -> Option<Self::Output<'a>> {
        Some(Err(StreamError::Refused(why)))
    }
}

/// Puts the wake a host recorded in the vocabulary's output sum.
fn wake_reply<'b, V: Yields<StreamWait>>(viewed: Viewed, view: ReadView<'b>) -> V::Output<'b> {
    let handle = viewed.handle;

    let woken = match viewed.from {
        Some(from) => Woken::Datagram { handle, from, view },
        None => Woken::Bytes { handle, view },
    };

    V::reply(Ok(Wake {
        now: viewed.now,
        woken,
    }))
}

/// Stream requests fail with a [`StreamError`].
macro_rules! stream_fallible {
    ($($q:ty),* $(,)?) => {
        $(
            impl Fallible for $q {
                type Error = StreamError;

                fn fail<'a>(err: StreamError) -> Self::Output<'a> {
                    Err(err)
                }
            }

            impl Route for $q {
                type Slot = StreamSlot;
            }
        )*
    };
}

stream_fallible!(
    StreamConnect,
    StreamOpen,
    StreamRead,
    StreamWrite,
    StreamUpgrade,
    StreamClose,
    StreamWait,
);

vocab! {
    Stream, StreamYield, StreamOutput {
        Connect(StreamConnect),
        Open(StreamOpen),
        Read(StreamRead),
        Write(StreamWrite),
        Upgrade(StreamUpgrade),
        Close(StreamClose),
        Wait(StreamWait),
    }
}

/// The stream group, embedded as `Stream(group crate::stream_group)`.
#[macro_export]
macro_rules! stream_group {
    (@yield) => { $crate::common::StreamYield };
    (@output $a:lifetime) => { $crate::common::StreamOutput<$a> };
    (@embed $io:tt, $($args:tt)*) => {
        $io::vocab!(@embed $crate::common::Stream, [
            $crate::common::StreamConnect,
            $crate::common::StreamOpen,
            $crate::common::StreamRead,
            $crate::common::StreamWrite,
            $crate::common::StreamUpgrade,
            $crate::common::StreamClose,
            $crate::common::StreamWait,
        ], $($args)*);
    };
}

/// What a session over streams asks.
pub trait StreamIo:
    Yields<StreamConnect> + Yields<StreamRead> + Yields<StreamWrite> + Yields<StreamClose>
{
}

impl<V> StreamIo for V where
    V: Yields<StreamConnect> + Yields<StreamRead> + Yields<StreamWrite> + Yields<StreamClose>
{
}

/// What a front deciding a connection's route asks: an open, never the
/// connect it fronts.
pub trait StreamOpenIo:
    Yields<StreamOpen> + Yields<StreamRead> + Yields<StreamWrite> + Yields<StreamClose>
{
}

impl<V> StreamOpenIo for V where
    V: Yields<StreamOpen> + Yields<StreamRead> + Yields<StreamWrite> + Yields<StreamClose>
{
}

/// The slot of the clock.
pub enum ClockSlot {}

/// The host's clock; touches no stream.
pub enum ClockNow {}

impl Request for ClockNow {
    type Params = ();
    type Output<'a> = Duration;
}

impl Route for ClockNow {
    type Slot = ClockSlot;
}

/// A sleep the host interrupted.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Interrupted;

/// Sleeps; touches no stream.
pub enum ClockSleep {}

impl Request for ClockSleep {
    type Params = Duration;
    type Output<'a> = Result<(), Interrupted>;
}

impl Route for ClockSleep {
    type Slot = ClockSlot;
}

/// The slot of the environment.
pub enum EnvSlot {}

/// Reads an environment variable.
pub enum EnvGet {}

impl Request for EnvGet {
    type Params = String;
    type Output<'a> = Option<String>;
}

impl Route for EnvGet {
    type Slot = EnvSlot;
}

/// No notification service.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Unavailable;

/// Sends a notification; served alone, it is its own slot.
pub enum NotifySend {}

impl Request for NotifySend {
    type Params = String;
    type Output<'a> = Result<(), Unavailable>;
}

impl Route for NotifySend {
    type Slot = NotifySend;
}

/// Lends the bytes moved into the layer's buffer, those unread below first.
impl Forward for StreamRead {
    async fn forward<V, W, B>(io: Io<V>, handle: Handle, mut answer: Answer<'_, W, B>)
    where
        V: Yields<Self>,
        W: Yields<Self>,
        B: HostBuffers,
    {
        let unread = io.peek(handle, |mut view| {
            match view.data().is_empty() && !view.eof() {
                true => None,
                false => Some(copy(&mut view, handle, &mut answer)),
            }
        });

        let copied = match unread.await {
            Some(copied) => copied,
            None => {
                let then = |reply: Result<ReadView<'_>, StreamError>| {
                    reply.map(|mut view| copy(&mut view, handle, &mut answer))
                };

                match io.r#yield::<StreamRead, _, _>(handle, then).await {
                    Ok(copied) => copied,
                    Err(err) => return answer.fail::<StreamRead>(err),
                }
            }
        };

        match copied {
            Ok(()) => answer.lend::<StreamRead>(handle),
            Err(full) => answer.fail::<StreamRead>(full.into()),
        }
    }
}

/// Upgrades below, refused there while bytes wait unread.
impl Forward for StreamUpgrade {
    async fn forward<V, W, B>(io: Io<V>, ask: UpgradeParams, answer: Answer<'_, W, B>)
    where
        V: Yields<Self>,
        W: Yields<Self>,
        B: HostBuffers,
    {
        let reply = io.upgrade(ask.handle, ask.host).await;
        answer.reply(W::reply(reply));
    }
}

/// Waits below, a stream's bytes or a message moved into the layer's
/// buffer; a message not fitting whole is dropped.
impl Forward for StreamWait {
    async fn forward<V, W, B>(io: Io<V>, ask: Watch, mut answer: Answer<'_, W, B>)
    where
        V: Yields<Self>,
        W: Yields<Self>,
        B: HostBuffers,
    {
        let then = |wake: Wake<'_>| match wake.woken {
            Woken::Bytes { handle, mut view } => {
                let copied = copy(&mut view, handle, &mut answer);
                (handle, None, wake.now, copied)
            }
            Woken::Datagram {
                handle,
                from,
                mut view,
            } => {
                let copied = copy(&mut view, handle, &mut answer).and_then(|()| {
                    match view.data().is_empty() {
                        true => Ok(()),
                        false => Err(ReadBufferFull(answer.buffers().view(handle).data().len())),
                    }
                });

                (handle, Some(from), wake.now, copied)
            }
        };

        match io.wait(ask, then).await {
            Err(err) => answer.fail::<StreamWait>(err),
            Ok((handle, from, now, Ok(()))) => answer.woken(handle, from, now),
            Ok((handle, from, _, Err(full))) => {
                if from.is_some() {
                    answer.buffers().drain(handle);
                }

                answer.fail::<StreamWait>(full.into())
            }
        }
    }
}

/// Requests whose reply owns its data go down and up as they are.
macro_rules! forward_owned {
    ($($q:ty),* $(,)?) => {
        $(
            impl Forward for $q {
                fn forward<V, W, B>(
                    io: Io<V>,
                    ask: Self::Params,
                    answer: Answer<'_, W, B>,
                ) -> impl Future<Output = ()>
                where
                    V: Yields<Self>,
                    W: Yields<Self>,
                    B: HostBuffers,
                {
                    owned::<Self, _, _, _, _>(io, ask, answer)
                }
            }
        )*
    };
}

forward_owned!(
    StreamConnect,
    StreamOpen,
    StreamWrite,
    StreamClose,
    ClockNow,
    ClockSleep,
    EnvGet,
    NotifySend,
);

/// The test requests, asked through the [`Io`] token.
pub trait TestAsk: Copy {
    /// The vocabulary the token asks over.
    type Vocab: Vocab;

    /// Asks for more bytes; `then` sees every unread one.
    fn read<F, T>(self, handle: Handle, then: F) -> impl Future<Output = Result<T, StreamError>>
    where
        Self::Vocab: Yields<StreamRead>,
        F: for<'r> FnOnce(ReadView<'r>) -> T;

    /// Reads until `then` returns something, unread bytes first without a
    /// read, failing with [`StreamError::Eof`] when the stream ends first.
    fn read_until<F, T>(
        self,
        handle: Handle,
        then: F,
    ) -> impl Future<Output = Result<T, StreamError>>
    where
        Self::Vocab: Yields<StreamRead>,
        F: for<'r> FnMut(ReadView<'r>) -> Option<T>;

    /// Writes every piece, copied once into one request.
    fn write(
        self,
        handle: Handle,
        pieces: &[&[u8]],
    ) -> impl Future<Output = Result<(), StreamError>>
    where
        Self::Vocab: Yields<StreamWrite>;

    /// Connects to `endpoint` as the application decides.
    fn connect(self, endpoint: &str) -> impl Future<Output = Result<Handle, StreamError>>
    where
        Self::Vocab: Yields<StreamConnect>;

    /// Opens a stream to `endpoint` itself.
    fn open(self, endpoint: &str) -> impl Future<Output = Result<Handle, StreamError>>
    where
        Self::Vocab: Yields<StreamOpen>;

    /// Upgrades a stream, refused while it holds unread bytes.
    fn upgrade(self, handle: Handle, host: String) -> impl Future<Output = Result<(), StreamError>>
    where
        Self::Vocab: Yields<StreamUpgrade>;

    /// Closes a stream.
    fn close(self, handle: Handle) -> impl Future<Output = Result<(), StreamError>>
    where
        Self::Vocab: Yields<StreamClose>;

    /// Waits for bytes or a message on the watched handles.
    fn wait<F, T>(self, watch: Watch, then: F) -> impl Future<Output = Result<T, StreamError>>
    where
        Self::Vocab: Yields<StreamWait>,
        F: for<'r> FnOnce(Wake<'r>) -> T;

    /// The host's clock.
    fn now(self) -> impl Future<Output = Duration>
    where
        Self::Vocab: Yields<ClockNow>;

    /// Sleeps for `duration`.
    fn sleep(self, duration: Duration) -> impl Future<Output = Result<(), Interrupted>>
    where
        Self::Vocab: Yields<ClockSleep>;

    /// Reads the variable `name`.
    fn env_get(self, name: &str) -> impl Future<Output = Option<String>>
    where
        Self::Vocab: Yields<EnvGet>;

    /// Sends the notification `text`.
    fn notify(self, text: &str) -> impl Future<Output = Result<(), Unavailable>>
    where
        Self::Vocab: Yields<NotifySend>;
}

impl<V: Vocab> TestAsk for Io<V> {
    type Vocab = V;

    fn read<F, T>(self, handle: Handle, then: F) -> impl Future<Output = Result<T, StreamError>>
    where
        V: Yields<StreamRead>,
        F: for<'r> FnOnce(ReadView<'r>) -> T,
    {
        let then = move |reply: Result<ReadView<'_>, StreamError>| reply.map(then);
        Yielding::<V, StreamRead, _>::new(handle, then)
    }

    async fn read_until<F, T>(self, handle: Handle, mut then: F) -> Result<T, StreamError>
    where
        V: Yields<StreamRead>,
        F: for<'r> FnMut(ReadView<'r>) -> Option<T>,
    {
        let mut done = |view: ReadView<'_>| {
            let eof = view.eof();

            match then(view) {
                Some(done) => Some(Ok(done)),
                None if eof => Some(Err(StreamError::Eof)),
                None => None,
            }
        };

        if let Some(done) = PeekOrRead::<V, StreamRead, _>::new(handle, &mut done).await? {
            return done;
        }

        loop {
            if let Some(done) = self.read(handle, &mut done).await? {
                return done;
            }
        }
    }

    fn write(
        self,
        handle: Handle,
        pieces: &[&[u8]],
    ) -> impl Future<Output = Result<(), StreamError>>
    where
        V: Yields<StreamWrite>,
    {
        let bytes = pieces.concat();
        Yielding::<V, StreamWrite, _>::new(WriteParams { handle, bytes }, |reply| reply)
    }

    fn connect(self, endpoint: &str) -> impl Future<Output = Result<Handle, StreamError>>
    where
        V: Yields<StreamConnect>,
    {
        Yielding::<V, StreamConnect, _>::new(endpoint.to_owned(), |reply| reply)
    }

    fn open(self, endpoint: &str) -> impl Future<Output = Result<Handle, StreamError>>
    where
        V: Yields<StreamOpen>,
    {
        Yielding::<V, StreamOpen, _>::new(endpoint.to_owned(), |reply| reply)
    }

    async fn upgrade(self, handle: Handle, host: String) -> Result<(), StreamError>
    where
        V: Yields<StreamUpgrade>,
    {
        match self.peek(handle, |view| view.data().len()).await {
            0 => {
                let ask = UpgradeParams { handle, host };
                self.r#yield::<StreamUpgrade, _, _>(ask, |reply| reply)
                    .await
            }
            unread => Err(StreamError::Unread(unread)),
        }
    }

    fn close(self, handle: Handle) -> impl Future<Output = Result<(), StreamError>>
    where
        V: Yields<StreamClose>,
    {
        Yielding::<V, StreamClose, _>::new(handle, |reply| reply)
    }

    fn wait<F, T>(self, watch: Watch, then: F) -> impl Future<Output = Result<T, StreamError>>
    where
        V: Yields<StreamWait>,
        F: for<'r> FnOnce(Wake<'r>) -> T,
    {
        let then = move |reply: Result<Wake<'_>, StreamError>| reply.map(then);
        Yielding::<V, StreamWait, _>::new(watch, then)
    }

    fn now(self) -> impl Future<Output = Duration>
    where
        V: Yields<ClockNow>,
    {
        Yielding::<V, ClockNow, _>::new((), |now| now)
    }

    fn sleep(self, duration: Duration) -> impl Future<Output = Result<(), Interrupted>>
    where
        V: Yields<ClockSleep>,
    {
        Yielding::<V, ClockSleep, _>::new(duration, |reply| reply)
    }

    fn env_get(self, name: &str) -> impl Future<Output = Option<String>>
    where
        V: Yields<EnvGet>,
    {
        Yielding::<V, EnvGet, _>::new(name.to_owned(), |value| value)
    }

    fn notify(self, text: &str) -> impl Future<Output = Result<(), Unavailable>>
    where
        V: Yields<NotifySend>,
    {
        Yielding::<V, NotifySend, _>::new(text.to_owned(), |reply| reply)
    }
}

/// The stream answers of a host, beside [`Answer`]'s own.
pub trait TestAnswer {
    /// The vocabulary of the request answered.
    type Vocab: Vocab;

    /// Records `n` bytes read into the spare space, zero for the end of
    /// the stream: the answer to a read.
    fn filled(self, handle: Handle, n: usize)
    where
        Self::Vocab: Yields<StreamRead>;

    /// Records a message of `n` bytes from `from`: the answer to a wait.
    fn received(self, handle: Handle, from: SocketAddr, n: usize, now: Duration)
    where
        Self::Vocab: Yields<StreamWait>;

    /// Records `n` bytes of a stream: the answer to a wait.
    fn streamed(self, handle: Handle, n: usize, now: Duration)
    where
        Self::Vocab: Yields<StreamWait>;

    /// Answers a wait with the bytes `handle`'s buffer already holds.
    fn woken(self, handle: Handle, from: Option<SocketAddr>, now: Option<Duration>)
    where
        Self::Vocab: Yields<StreamWait>;
}

impl<V: Vocab, B: HostBuffers> TestAnswer for Answer<'_, V, B> {
    type Vocab = V;

    fn filled(mut self, handle: Handle, n: usize)
    where
        V: Yields<StreamRead>,
    {
        self.buffers().filled(handle, n);
        self.lend::<StreamRead>(handle);
    }

    fn received(mut self, handle: Handle, from: SocketAddr, n: usize, now: Duration)
    where
        V: Yields<StreamWait>,
    {
        self.buffers().filled(handle, n);
        self.woken(handle, Some(from), Some(now));
    }

    fn streamed(mut self, handle: Handle, n: usize, now: Duration)
    where
        V: Yields<StreamWait>,
    {
        self.buffers().filled(handle, n);
        self.woken(handle, None, Some(now));
    }

    fn woken(self, handle: Handle, from: Option<SocketAddr>, now: Option<Duration>)
    where
        V: Yields<StreamWait>,
    {
        self.viewed(Viewed { handle, from, now }, wake_reply::<V>);
    }
}
