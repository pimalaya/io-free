//! # Application catalogue
//!
//! Catalogues declared with `app!` running coroutines blocking: a library
//! coroutine reaching its modules with no match written, a stream module
//! answering connects through a decision coroutine nested on the same
//! catalogue, an override, a module borrowing a sink, a catalogue
//! borrowing nothing, a stream closed out of its out-of-step mark by a run
//! of its close, one module owning every stream of its slot, lines
//! following their `#[cfg]`, and read buffers a session keeps across the
//! `App` of each call.

use std::{
    cell::RefCell,
    collections::VecDeque,
    marker::PhantomData,
    mem,
    panic::{self, AssertUnwindSafe},
    sync::Arc,
};

use io_free::{
    app::Slot,
    buffer::{Handle, HostBuffers, ReadBuffers},
    io::Io,
    run::Run,
    vocab::Yields,
};

use common::{
    EnvGet, EnvSlot, NotifySend, StreamConnect, StreamError, StreamIo, StreamOpen, StreamRead,
    TestAsk, Unavailable, Watch, Woken,
};
use io_free::pump::Refused;

mod common;

/// A scripted peer and the plain host serving the stream group over it.
mod peer {
    use std::collections::VecDeque;

    use io_free::{
        buffer::{Handle, HostBuffers},
        pump::Answer,
        vocab::Yields,
    };

    use crate::common::{
        StreamClose, StreamConnect, StreamOpen, StreamRead, StreamWrite, StreamYield, TestAnswer,
    };

    /// What the host saw, and what its peer sends, one entry per read.
    #[derive(Default)]
    pub struct StreamPeer {
        pub reads: VecDeque<&'static [u8]>,
        pub seen: Vec<String>,
        pub next: u32,
    }

    impl StreamPeer {
        /// Answers a stream request: a silent peer panics, as a host
        /// giving up mid-command. A close forgets nothing: the pump does.
        pub fn answer<V, B>(&mut self, ask: StreamYield, mut answer: Answer<'_, V, B>)
        where
            V: Yields<StreamConnect>
                + Yields<StreamOpen>
                + Yields<StreamRead>
                + Yields<StreamWrite>
                + Yields<StreamClose>,
            B: HostBuffers,
        {
            match ask {
                StreamYield::Connect(endpoint) => {
                    self.next += 1;
                    self.seen.push(format!("connect {endpoint}"));
                    answer.reply(<V as Yields<StreamConnect>>::reply(Ok(Handle(self.next))));
                }
                StreamYield::Open(endpoint) => {
                    self.next += 1;
                    self.seen.push(format!("open {endpoint}"));
                    answer.reply(<V as Yields<StreamOpen>>::reply(Ok(Handle(self.next))));
                }
                StreamYield::Write(params) => {
                    let line = String::from_utf8_lossy(&params.bytes);
                    self.seen
                        .push(format!("write {} {}", params.handle.0, line.trim()));
                    answer.reply(<V as Yields<StreamWrite>>::reply(Ok(())));
                }
                StreamYield::Read(handle) => {
                    self.seen.push(format!("read {}", handle.0));
                    let bytes = self.reads.pop_front().expect("peer silent");

                    let spare = match answer.spare(handle) {
                        Ok(spare) => spare,
                        Err(full) => return answer.fail::<StreamRead>(full.into()),
                    };

                    let (now, later) = bytes.split_at(bytes.len().min(spare.len()));
                    spare[..now.len()].copy_from_slice(now);

                    if !later.is_empty() {
                        self.reads.push_front(later);
                    }

                    answer.filled(handle, now.len());
                }
                StreamYield::Close(handle) => {
                    self.seen.push(format!("close {}", handle.0));
                    answer.reply(<V as Yields<StreamClose>>::reply(Ok(())));
                }
                _ => panic!("unexpected stream request"),
            }
        }
    }
}

/// A stream module deciding each connection's route from the environment:
/// direct, or through a line-based proxy named by `PROXY`.
mod stream_proxy {
    use std::future::Future;

    use io_free::{
        app::{self, Serve},
        buffer::{Handle, HostBuffers},
        io::Io,
        pump::Answer,
        vocab::Yields,
    };

    use crate::{
        common::{
            EnvGet, Stream, StreamConnect, StreamError, StreamIo, StreamOpenIo, StreamSlot,
            StreamYield, TestAsk,
        },
        peer::StreamPeer,
    };

    /// What the peer of every stream sends.
    pub struct StreamView {
        pub reads: Vec<&'static [u8]>,
    }

    /// The plain host, and the front deciding the route.
    pub struct StreamProxy {
        pub host: StreamPeer,
    }

    impl<'a> app::Module<'a> for StreamProxy {
        type Vocab = Stream;
        type View = &'a StreamView;

        fn new(view: &'a StreamView) -> Self {
            let host = StreamPeer {
                reads: view.reads.iter().copied().collect(),
                ..Default::default()
            };

            Self { host }
        }
    }

    impl<V> Serve<Stream, V> for StreamProxy
    where
        V: StreamIo + StreamOpenIo + Yields<EnvGet>,
    {
        fn serve<B: HostBuffers>(&mut self, ask: StreamYield, answer: Answer<'_, V, B>) {
            self.host.answer(ask, answer)
        }

        fn front(
            &self,
            io: Io<V>,
            ask: StreamYield,
        ) -> Result<impl Future<Output = V::Output<'static>> + use<V>, StreamYield> {
            match ask {
                StreamYield::Connect(endpoint) => {
                    Ok(
                        async move { <V as Yields<StreamConnect>>::reply(connect(io, endpoint).await) },
                    )
                }
                ask => Err(ask),
            }
        }
    }

    /// Opens `endpoint` directly, or through the proxy `PROXY` names.
    pub async fn connect<V>(io: Io<V>, endpoint: String) -> Result<Handle, StreamError>
    where
        V: StreamOpenIo + Yields<EnvGet>,
    {
        let Some(proxy) = io.env_get("PROXY").await else {
            return io.open(&endpoint).await;
        };

        let handle = io.open(&format!("{proxy}:1080")).await?;
        let tunnel = format!("CONNECT {endpoint}\n");
        io.write(handle, &[tunnel.as_bytes()]).await?;

        io.read_until(handle, |mut view| {
            let end = view.data().iter().position(|byte| *byte == b'\n')?;
            view.consume(end + 1);
            Some(())
        })
        .await?;

        Ok(handle)
    }

    /// The module `app!` reads.
    pub type Module<'a> = StreamProxy;

    /// Its slot.
    pub type Slot = StreamSlot;
}

/// An environment read from the configuration's own pairs.
mod env_map {
    use io_free::{
        app::{self, Serve},
        buffer::HostBuffers,
        pump::Answer,
        vocab::Yields,
    };

    use crate::common::{EnvGet, EnvSlot};

    /// The variables, as pairs.
    pub struct EnvView {
        pub vars: Vec<(&'static str, &'static str)>,
    }

    /// Answers from the view it borrows.
    pub struct EnvMap<'a> {
        vars: &'a [(&'static str, &'static str)],
    }

    impl<'a> app::Module<'a> for EnvMap<'a> {
        type Vocab = EnvGet;
        type View = &'a EnvView;

        fn new(view: &'a EnvView) -> Self {
            Self { vars: &view.vars }
        }
    }

    impl<V: Yields<EnvGet>> Serve<EnvGet, V> for EnvMap<'_> {
        fn serve<B: HostBuffers>(&mut self, name: String, answer: Answer<'_, V, B>) {
            let value = self.vars.iter().find(|(key, _)| *key == name);
            answer.reply(V::reply(value.map(|(_, value)| String::from(*value))));
        }
    }

    /// The module `app!` reads.
    pub type Module<'a> = EnvMap<'a>;

    /// Its slot.
    pub type Slot = EnvSlot;
}

/// An empty environment, built from nothing.
mod env_none {
    use io_free::{
        app::{self, Serve},
        buffer::HostBuffers,
        pump::Answer,
        vocab::Yields,
    };

    use crate::common::{EnvGet, EnvSlot};

    /// Answers every variable as unset.
    pub struct EnvNone;

    impl app::Module<'_> for EnvNone {
        type Vocab = EnvGet;
        type View = ();

        fn new((): ()) -> Self {
            Self
        }
    }

    impl<V: Yields<EnvGet>> Serve<EnvGet, V> for EnvNone {
        fn serve<B: HostBuffers>(&mut self, _: String, answer: Answer<'_, V, B>) {
            answer.reply(V::reply(None));
        }
    }

    /// The module `app!` reads.
    pub type Module<'a> = EnvNone;

    /// Its slot.
    pub type Slot = EnvSlot;
}

/// Notifications pushed into a sink the configuration borrows, failing
/// when it has none.
mod notify_sink {
    use std::cell::RefCell;

    use io_free::{
        app::{self, Serve},
        buffer::HostBuffers,
        pump::Answer,
        vocab::Yields,
    };

    use crate::common::{NotifySend, Unavailable};

    /// The sink, borrowed from the application.
    pub struct NotifyView<'s> {
        pub sink: Option<&'s RefCell<Vec<String>>>,
    }

    /// Holds the borrowed sink.
    pub struct NotifySink<'a> {
        sink: Option<&'a RefCell<Vec<String>>>,
    }

    impl<'a> app::Module<'a> for NotifySink<'a> {
        type Vocab = NotifySend;
        type View = &'a NotifyView<'a>;

        fn new(view: &'a NotifyView<'a>) -> Self {
            Self { sink: view.sink }
        }
    }

    impl<V: Yields<NotifySend>> Serve<NotifySend, V> for NotifySink<'_> {
        fn serve<B: HostBuffers>(&mut self, text: String, answer: Answer<'_, V, B>) {
            let reply = match self.sink {
                Some(sink) => {
                    sink.borrow_mut().push(text);
                    Ok(())
                }
                None => Err(Unavailable),
            };

            answer.reply(V::reply(reply));
        }
    }

    /// The module `app!` reads.
    pub type Module<'a> = NotifySink<'a>;

    /// Its slot: the request itself, served alone.
    pub type Slot = NotifySend;
}

/// A stream module serving the whole group from one handle table: every
/// stream numbered by one counter, closed alike.
mod stream_table {
    use io_free::{
        app::{self, Serve},
        buffer::{Handle, HostBuffers},
        pump::Answer,
        vocab::Yields,
    };

    use crate::common::{
        Stream, StreamClose, StreamConnect, StreamSlot, StreamWait, StreamYield, TestAnswer,
    };

    /// What the host saw, and the handles it holds.
    #[derive(Default)]
    pub struct StreamTable {
        pub seen: Vec<String>,
        pub open: Vec<u32>,
        next: u32,
    }

    impl app::Module<'_> for StreamTable {
        type Vocab = Stream;
        type View = ();

        fn new((): ()) -> Self {
            Self::default()
        }
    }

    impl<V> Serve<Stream, V> for StreamTable
    where
        V: Yields<StreamConnect> + Yields<StreamWait> + Yields<StreamClose>,
    {
        fn serve<B: HostBuffers>(&mut self, ask: StreamYield, mut answer: Answer<'_, V, B>) {
            match ask {
                StreamYield::Connect(_) => {
                    self.next += 1;
                    self.open.push(self.next);
                    self.seen.push(format!("connect {}", self.next));
                    answer.reply(<V as Yields<StreamConnect>>::reply(Ok(Handle(self.next))));
                }
                StreamYield::Wait(watch) => {
                    let handle = *watch.as_slice().last().unwrap();
                    self.seen.push(format!("wait {}", handle.0));
                    let spare = answer.spare(handle).unwrap();
                    spare[..4].copy_from_slice(b"ping");
                    let from = "192.0.2.9:3478".parse().unwrap();
                    answer.received(handle, from, 4, Default::default());
                }
                StreamYield::Close(handle) => {
                    self.seen.push(format!("close {}", handle.0));
                    self.open.retain(|open| *open != handle.0);
                    answer.reply(<V as Yields<StreamClose>>::reply(Ok(())));
                }
                _ => panic!("unexpected stream request"),
            }
        }
    }

    /// The module `app!` reads.
    pub type Module<'a> = StreamTable;

    /// Its slot.
    pub type Slot = StreamSlot;
}

mod whole {
    io_free::app! {
        stream: crate::stream_table;
    }
}

mod direct {
    io_free::app! {
        stream: crate::stream_proxy;
        env: crate::env_none;
    }
}

mod proxied {
    io_free::app! {
        stream: crate::stream_proxy;
        env: crate::env_map;
        notify: crate::notify_sink;
    }
}

mod bare {
    io_free::app! {
        env: crate::env_none;
    }
}

/// An environment read from pairs the configuration shares.
mod env_shared {
    use std::sync::Arc;

    use io_free::{
        app::{self, Serve},
        buffer::HostBuffers,
        pump::Answer,
        vocab::Yields,
    };

    use crate::{
        common::{EnvGet, EnvSlot},
        env_map::EnvView,
    };

    /// Answers from the view it shares.
    pub struct EnvShared {
        pub view: Arc<EnvView>,
    }

    impl app::Module<'_> for EnvShared {
        type Vocab = EnvGet;
        type View = Arc<EnvView>;

        fn new(view: Arc<EnvView>) -> Self {
            Self { view }
        }
    }

    impl<V: Yields<EnvGet>> Serve<EnvGet, V> for EnvShared {
        fn serve<B: HostBuffers>(&mut self, name: String, answer: Answer<'_, V, B>) {
            let value = self.view.vars.iter().find(|(key, _)| *key == name);
            answer.reply(V::reply(value.map(|(_, value)| String::from(*value))));
        }
    }

    /// The module `app!` reads.
    pub type Module<'a> = EnvShared;

    /// Its slot.
    pub type Slot = EnvSlot;
}

mod shared {
    io_free::app! {
        env: crate::env_shared;
    }
}

mod mixed {
    io_free::app! {
        env: crate::env_shared;
        notify: crate::notify_sink;
    }
}

/// One catalogue whose lines follow their `#[cfg]`: the environment always
/// on, named through this module's import, the notifications always off,
/// their path naming no module, as a feature's crate left out of a build.
mod gated {
    use crate::env_map;

    io_free::app! {
        #[cfg(all())]
        env: env_map;
        #[cfg(any())]
        notify: crate::unbuilt;
    }

    /// Takes apart what the catalogue generated with exhaustive patterns: a
    /// field or a variant of the line gated out breaks them.
    pub fn left(modules: AppModules<'_>, ask: AppYield, output: AppOutput<'_>) -> usize {
        let AppModules {
            env: _,
            lifetime: _,
        } = modules;

        let ask = match ask {
            AppYield::env(name) => name.len(),
        };

        let output = match output {
            AppOutput::env(value) => value.map_or(0, |value| value.len()),
        };

        ask + output
    }
}

/// A catalogue whose every line is gated out.
mod gated_out {
    io_free::app! {
        #[cfg(any())]
        env: crate::unbuilt;
    }
}

/// Whether the vocabulary `V` holds a module in slot `S`: the inherent
/// `holds` when it does, [`NoSlot`]'s otherwise.
struct SlotProbe<V, S>(PhantomData<(V, S)>);

impl<V: Slot<S>, S> SlotProbe<V, S> {
    fn holds(&self) -> bool {
        true
    }
}

/// The answer of [`SlotProbe`] for a vocabulary missing the slot.
trait NoSlot {
    fn holds(&self) -> bool {
        false
    }
}

impl<V, S> NoSlot for SlotProbe<V, S> {}

/// A configuration sharing its environment view, lending its sink.
struct SharedConfig<'s> {
    env: Arc<env_map::EnvView>,
    notify: notify_sink::NotifyView<'s>,
}

impl AsRef<Arc<env_map::EnvView>> for SharedConfig<'_> {
    fn as_ref(&self) -> &Arc<env_map::EnvView> {
        &self.env
    }
}

impl<'s> AsRef<notify_sink::NotifyView<'s>> for SharedConfig<'s> {
    fn as_ref(&self) -> &notify_sink::NotifyView<'s> {
        &self.notify
    }
}

fn shared_config<'s>(sink: Option<&'s RefCell<Vec<String>>>) -> SharedConfig<'s> {
    let vars = vec![("PROXY", "proxy.test")];

    SharedConfig {
        env: Arc::new(env_map::EnvView { vars }),
        notify: notify_sink::NotifyView { sink },
    }
}

/// The application's configuration, with a projection per module view.
struct Config<'s> {
    stream: stream_proxy::StreamView,
    env: env_map::EnvView,
    notify: notify_sink::NotifyView<'s>,
}

impl AsRef<stream_proxy::StreamView> for Config<'_> {
    fn as_ref(&self) -> &stream_proxy::StreamView {
        &self.stream
    }
}

impl AsRef<env_map::EnvView> for Config<'_> {
    fn as_ref(&self) -> &env_map::EnvView {
        &self.env
    }
}

impl<'s> AsRef<notify_sink::NotifyView<'s>> for Config<'s> {
    fn as_ref(&self) -> &notify_sink::NotifyView<'s> {
        &self.notify
    }
}

fn config<'s>(
    reads: Vec<&'static [u8]>,
    proxy: bool,
    sink: Option<&'s RefCell<Vec<String>>>,
) -> Config<'s> {
    let vars = match proxy {
        true => vec![("PROXY", "proxy.test")],
        false => Vec::new(),
    };

    Config {
        stream: stream_proxy::StreamView { reads },
        env: env_map::EnvView { vars },
        notify: notify_sink::NotifyView { sink },
    }
}

/// A library's session: connects, reads a greeting line, says hello,
/// closes. Bounded by what it asks, never by a catalogue.
async fn hello<V: StreamIo>(io: Io<V>) -> Result<String, StreamError> {
    let handle = connect(io).await?;
    let greeting = line(io, handle).await?;
    io.write(handle, &[b"HI\n"]).await?;
    io.close(handle).await?;
    Ok(greeting)
}

async fn connect<V: Yields<StreamConnect>>(io: Io<V>) -> Result<Handle, StreamError> {
    io.connect("example.org:143").await
}

async fn line<V: Yields<StreamRead>>(io: Io<V>, handle: Handle) -> Result<String, StreamError> {
    io.read_until(handle, |mut view| {
        let end = view.data().iter().position(|byte| *byte == b'\n')?;
        let line = String::from_utf8_lossy(&view.data()[..end]).into_owned();
        view.consume(end + 1);
        Some(line)
    })
    .await
}

#[test]
fn a_library_coroutine_runs_on_the_catalogue() {
    let config = config(vec![b"* HELLO\n"], false, None);
    let mut app = direct::App::new(&config);

    let greeting = app.run(hello).unwrap();

    assert_eq!(greeting, "* HELLO");
    assert_eq!(
        app.modules.stream.host.seen,
        ["open example.org:143", "read 1", "write 1 HI", "close 1"],
    );
}

/// The front's own requests reach the catalogue: the environment module
/// answers its `EnvGet`, the plain host its `StreamOpen` and the tunnel's
/// bytes. The greeting came in the proxy's read and reaches the session
/// through the lent buffer, with no second read.
#[test]
fn a_connect_goes_through_the_module_front() {
    let config = config(vec![b"OK\n* HELLO\n"], true, None);
    let mut app = proxied::App::new(&config);

    let greeting = app.run(hello).unwrap();

    assert_eq!(greeting, "* HELLO");
    assert_eq!(
        app.modules.stream.host.seen,
        [
            "open proxy.test:1080",
            "write 1 CONNECT example.org:143",
            "read 1",
            "write 1 HI",
            "close 1",
        ],
    );
}

/// The same coroutine on two catalogues differing by their environment
/// module only: one goes direct, the other through the proxy.
#[test]
fn an_overridden_module_answers_in_its_slot() {
    let config = config(vec![b"OK\n", b"* HELLO\n"], true, None);

    let mut direct = direct::App::new(&config);
    direct.run(connect).unwrap();

    let mut proxied = proxied::App::new(&config);
    proxied.run(connect).unwrap();

    assert_eq!(direct.modules.stream.host.seen, ["open example.org:143"]);
    assert_eq!(
        proxied.modules.stream.host.seen,
        [
            "open proxy.test:1080",
            "write 1 CONNECT example.org:143",
            "read 1",
        ],
    );
}

#[test]
fn a_module_borrows_its_sink() {
    let sink = RefCell::new(Vec::new());
    let config = config(Vec::new(), false, Some(&sink));
    let mut app = proxied::App::new(&config);

    let notify = |io: Io<proxied::AppVocab>| io.notify("Mail: 2 new");

    app.run(notify).unwrap();
    app.run(notify).unwrap();

    assert_eq!(*sink.borrow(), ["Mail: 2 new", "Mail: 2 new"]);
}

#[test]
fn a_failed_request_and_the_coroutine_goes_on() {
    let config = config(Vec::new(), false, None);
    let mut app = proxied::App::new(&config);

    let (notified, after) = app.run(|io| async move {
        let notified = io.notify("Mail").await;
        let after = io.env_get("PROXY").await;
        (notified, after)
    });

    assert_eq!(notified, Err(Unavailable));
    assert_eq!(after, None);
}

/// Every module borrows nothing: the catalogue still takes the
/// configuration's lifetime, and any configuration builds it.
#[test]
fn a_catalogue_borrowing_nothing_builds_from_any_configuration() {
    let mut app = bare::App::new(&());
    let value = app.run(|io| io.env_get("HOME"));
    assert_eq!(value, None);
}

/// A module sharing its view borrows nothing of the configuration: an
/// `App<'static>` is built from one dropped right after.
#[test]
fn an_app_owning_its_views_outlives_its_configuration() {
    let mut app: shared::App<'static> = {
        let config = shared_config(None);
        shared::App::new(&config)
    };

    assert_eq!(Arc::strong_count(&app.modules.env.view), 1);

    let value = app.run(|io| io.env_get("PROXY"));
    assert_eq!(value, Some(String::from("proxy.test")));
}

/// A shared view and a borrowed one sit in one catalogue, each module
/// built from its own.
#[test]
fn a_shared_view_and_a_borrowed_one_build_one_app() {
    let sink = RefCell::new(Vec::new());
    let config = shared_config(Some(&sink));
    let mut app = mixed::App::new(&config);

    assert_eq!(Arc::strong_count(&config.env), 2);

    app.run(|io| async move {
        let proxy = io.env_get("PROXY").await.unwrap();
        io.notify(&format!("Proxy: {proxy}")).await
    })
    .unwrap();

    assert_eq!(*sink.borrow(), ["Proxy: proxy.test"]);
}

/// A host panicking mid-read drops the run: the stream is out of step,
/// refused unseen by the host, until a run of its close clears it, its
/// buffer forgotten by the pump whatever the host does.
#[test]
fn closing_a_stream_clears_its_out_of_step_mark() {
    let config = config(Vec::new(), false, None);
    let mut app = direct::App::new(&config);
    let handle = app.run(connect).unwrap();

    let unwound = panic::catch_unwind(AssertUnwindSafe(|| app.run(|io| line(io, handle))));
    assert!(unwound.is_err());
    assert!(app.buffers.out_of_step(handle));

    let err = app.run(|io| line(io, handle)).unwrap_err();
    assert!(matches!(err, StreamError::Refused(Refused::OutOfStep)));

    app.run(|io| io.close(handle)).unwrap();
    assert!(!app.buffers.out_of_step(handle));

    app.modules.stream.host.reads = VecDeque::from([b"* BACK\n".as_slice()]);
    let greeting = app.run(|io| line(io, handle)).unwrap();

    assert_eq!(greeting, "* BACK");
    assert_eq!(
        app.modules.stream.host.seen,
        ["open example.org:143", "read 1", "close 1", "read 1"],
    );
}

/// Replacing the buffers before the first run sizes every stream's.
#[test]
fn an_application_sizes_the_read_buffers() {
    let config = config(vec![b"* HELLO, A LONG GREETING\n"], false, None);
    let mut app = direct::App::new(&config);
    app.buffers = ReadBuffers::new(4, 8);

    let err = app.run(hello).unwrap_err();
    assert!(matches!(err, StreamError::BufferFull(_)));
}

/// Read buffers a session keeps across the `App` of each call.
fn session_buffers() -> ReadBuffers {
    ReadBuffers::new(64, 1024)
}

/// What `App::with_buffers` guards against: a session moving its buffers
/// into the `App` and back, a placeholder left in their place, loses the
/// out-of-step mark when a panic skips the move back. The next run fails
/// on the placeholder's zero capacity; a placeholder able to read would
/// read the late reply as its own.
#[test]
fn buffers_moved_into_the_app_lose_their_mark_on_a_panic() {
    let config = config(Vec::new(), false, None);
    let mut session = session_buffers();
    let mut app = direct::App::new(&config);
    let handle = app.run(connect).unwrap();

    let unwound = panic::catch_unwind(AssertUnwindSafe(|| {
        app.buffers = mem::replace(&mut session, ReadBuffers::new(0, 0));
        let read = app.run(|io| line(io, handle));
        session = mem::replace(&mut app.buffers, ReadBuffers::new(0, 0));
        read
    }));
    assert!(unwound.is_err());
    assert!(app.buffers.out_of_step(handle));
    assert!(!session.out_of_step(handle));

    let mut next = direct::App::new(&config);
    next.modules.stream.host.reads = VecDeque::from([b"* LATE REPLY\n".as_slice()]);
    next.buffers = mem::replace(&mut session, ReadBuffers::new(0, 0));
    let err = next.run(|io| line(io, handle)).unwrap_err();
    assert!(matches!(err, StreamError::BufferFull(_)), "{err:?}");
}

/// A run over a session's buffers panicking mid-read marks them, the
/// `App`'s own untouched: nothing moves, so nothing is left behind. The
/// next run is refused until a run of the close clears the mark.
#[test]
fn a_run_over_borrowed_buffers_keeps_its_mark_on_a_panic() {
    let config = config(Vec::new(), false, None);
    let mut session = session_buffers();
    let mut app = direct::App::new(&config);
    let handle = app.with_buffers(&mut session).run(connect).unwrap();

    let unwound = panic::catch_unwind(AssertUnwindSafe(|| {
        app.with_buffers(&mut session).run(|io| line(io, handle))
    }));
    assert!(unwound.is_err());
    assert!(session.out_of_step(handle));
    assert!(!app.buffers.out_of_step(handle));

    let err = app.with_buffers(&mut session).run(|io| line(io, handle));
    assert!(matches!(err, Err(StreamError::Refused(Refused::OutOfStep))));

    let closed = app.with_buffers(&mut session).run(|io| io.close(handle));
    assert!(closed.is_ok());
    assert!(!session.out_of_step(handle));
}

/// A fresh `App` per call over one session's buffers, as a binding whose
/// transport lives one call: the bytes read past a reply wait in the
/// session for the next call's `App`, which asks its host nothing.
#[test]
fn unread_bytes_cross_apps_through_borrowed_buffers() {
    let config = config(vec![b"* ONE\n* TWO\n"], false, None);
    let mut session = session_buffers();

    let mut first = direct::App::new(&config);
    let handle = first.with_buffers(&mut session).run(connect).unwrap();
    let one = first.with_buffers(&mut session).run(|io| line(io, handle));
    drop(first);

    let mut second = direct::App::new(&config);
    second.modules.stream.host.reads = VecDeque::new();
    let two = second.with_buffers(&mut session).run(|io| line(io, handle));

    assert_eq!(one.unwrap(), "* ONE");
    assert_eq!(two.unwrap(), "* TWO");
    assert!(second.modules.stream.host.seen.is_empty());
}

/// Every request of the slot reaches its one module: streams numbered from
/// one table, a wait on several of them answered with a message, a close
/// for each.
#[test]
fn one_module_owns_every_stream_of_its_slot() {
    let mut app = whole::App::new(&());

    let message = app.run(|io| async move {
        let first = connect(io).await?;
        let second = connect(io).await?;

        let message = io
            .wait(Watch::of(&[first, second]), |wake| match wake.woken {
                Woken::Datagram { view, .. } => view.data().to_vec(),
                Woken::Bytes { .. } => Vec::new(),
            })
            .await?;

        io.close(second).await?;
        io.close(first).await?;
        Ok::<_, StreamError>(message)
    });

    assert_eq!(message.unwrap(), b"ping");
    assert!(app.modules.stream.open.is_empty());
    assert_eq!(
        app.modules.stream.seen,
        ["connect 1", "connect 2", "wait 2", "close 2", "close 1"],
    );
}

/// The line on is a module like any other; the line off adds no field, no
/// variant and no slot, and the `App` builds without its view.
#[test]
fn a_catalogue_line_follows_its_cfg() {
    let config = config(Vec::new(), true, None);
    let mut app = gated::App::new(&config);

    let value = app.run(|io| io.env_get("PROXY"));
    assert_eq!(value, Some(String::from("proxy.test")));

    let ask = gated::AppYield::env(String::from("PROXY"));
    let output = gated::AppOutput::env(None);
    assert_eq!(gated::left(app.modules, ask, output), 5);

    assert!(SlotProbe::<gated::AppVocab, EnvSlot>(PhantomData).holds());
    assert!(!SlotProbe::<gated::AppVocab, NotifySend>(PhantomData).holds());
    assert!(SlotProbe::<proxied::AppVocab, NotifySend>(PhantomData).holds());
}

/// A catalogue gated out whole builds from anything and runs a coroutine
/// asking nothing.
#[test]
fn a_catalogue_gated_out_whole_runs_what_asks_nothing() {
    let mut app = gated_out::App::new(&());
    assert_eq!(app.run(|_| async { 7 }), 7);
}

io_free::vocab! {
    Inner, InnerYield, InnerOutput {
        Open(StreamOpen),
        Env(EnvGet),
        Notify(NotifySend),
    }
}

/// A layer run on the catalogue passes opens, environment reads and
/// notifications down as they are.
#[test]
fn a_layer_forwards_its_requests_into_the_catalogue() {
    use std::pin::pin;

    use io_free::pump::{Pump, PumpState};

    let sink = RefCell::new(Vec::new());
    let config = config(Vec::new(), true, Some(&sink));
    let mut app = proxied::App::new(&config);

    let inner = |io: Io<Inner>| async move {
        let handle = io.open("/run/x").await.unwrap();
        let proxy = io.env_get("PROXY").await;
        io.notify(&format!("Open: {handle:?}")).await.unwrap();
        proxy
    };

    let proxy = app.run(|io| async move {
        let inner = pin!(inner(Io::new()));
        let mut buffers = ReadBuffers::new(0, 0);
        let mut pump = Pump::<Inner, _, _>::new(inner, &mut buffers);

        loop {
            match pump.resume() {
                PumpState::Yielded { request, answer } => request.forward(io, answer).await,
                PumpState::Complete(output) => break output,
            }
        }
    });

    assert_eq!(proxy, Some(String::from("proxy.test")));
    assert_eq!(app.modules.stream.host.seen, ["open /run/x"]);
    assert_eq!(*sink.borrow(), ["Open: Handle(1)"]);
}
