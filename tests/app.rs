//! # Application catalogue
//!
//! Catalogues declared with `app!` running coroutines blocking: a library
//! coroutine reaching its modules with no match written, a net module
//! answering connects through a decision coroutine nested on the same
//! catalogue, an override, a module borrowing a sink, a catalogue
//! borrowing nothing, a stream closed out of its out-of-step mark, and one
//! net module owning streams and datagram sockets alike.

use std::{
    cell::RefCell,
    collections::VecDeque,
    error::Error,
    panic::{self, AssertUnwindSafe},
    sync::Arc,
};

use io_free::{
    buffer::{HostBuffers, ReadBuffers},
    env::EnvGetError,
    io::Io,
    net::{
        connect::{NetConnect, NetEndpoint, NetProfile},
        *,
    },
    notify::{NotifySendError, NotifySendParams},
    run::Run,
    vocab::Yields,
};

/// A notification of `summary` over `body`, with no sound.
fn notification(summary: &str, body: &str) -> NotifySendParams {
    NotifySendParams {
        summary: String::from(summary),
        body: String::from(body),
        sound_name: None,
    }
}

/// A scripted peer and the plain host serving the `Net` group over it.
mod peer {
    use std::collections::VecDeque;

    use io_free::{
        buffer::HostBuffers,
        net::{
            connect::{NetConnect, NetEndpoint, NetOpen},
            *,
        },
        pump::Answer,
        vocab::Yields,
    };

    /// What the host saw, and what its peer sends, one entry per read.
    #[derive(Default)]
    pub struct NetPeer {
        pub reads: VecDeque<&'static [u8]>,
        pub seen: Vec<String>,
        pub next: u32,
    }

    impl NetPeer {
        /// Answers a stream request: a silent peer panics, as a host
        /// giving up mid-command.
        pub fn answer<V, B>(&mut self, ask: NetYield, mut answer: Answer<'_, V, B>)
        where
            V: Yields<NetOpen> + NetIo,
            B: HostBuffers,
        {
            match ask {
                NetYield::Connect(to) => {
                    self.next += 1;
                    self.seen.push(format!("connect {}", name(&to.endpoint)));
                    answer.reply(<V as Yields<NetConnect>>::reply(Ok(Handle(self.next))));
                }
                NetYield::Open(to) => {
                    self.next += 1;
                    self.seen.push(format!("open {}", name(&to.endpoint)));
                    answer.reply(<V as Yields<NetOpen>>::reply(Ok(Handle(self.next))));
                }
                NetYield::Write(params) => {
                    let line = String::from_utf8_lossy(&params.bytes);
                    self.seen
                        .push(format!("write {} {}", params.handle.0, line.trim()));
                    answer.reply(<V as Yields<NetWrite>>::reply(Ok(())));
                }
                NetYield::Read(params) => {
                    let handle = params.handle;
                    self.seen.push(format!("read {}", handle.0));
                    let bytes = self.reads.pop_front().expect("peer silent");

                    let spare = match answer.spare(handle) {
                        Ok(spare) => spare,
                        Err(full) => return answer.fail::<NetRead>(full.into()),
                    };

                    let (now, later) = bytes.split_at(bytes.len().min(spare.len()));
                    spare[..now.len()].copy_from_slice(now);

                    if !later.is_empty() {
                        self.reads.push_front(later);
                    }

                    answer.filled(handle, now.len());
                }
                NetYield::Close(handle) => {
                    self.seen.push(format!("close {}", handle.0));
                    answer.buffers().remove(handle);
                    answer.reply(<V as Yields<NetClose>>::reply(Ok(())));
                }
                _ => panic!("unexpected stream request"),
            }
        }
    }

    pub fn name(endpoint: &NetEndpoint) -> String {
        match endpoint {
            NetEndpoint::Tcp { host, port } => format!("{host}:{port}"),
            _ => String::from("unix"),
        }
    }
}

/// A net module deciding each connection's route from the environment:
/// direct, or through a line-based proxy named by `PROXY`.
mod net_proxy {
    use std::future::Future;

    use io_free::{
        app::{self, Serve},
        buffer::HostBuffers,
        env::EnvGet,
        io::Io,
        net::{
            connect::{NetConnect, NetConnectTo, NetEndpoint},
            *,
        },
        pump::Answer,
        slot,
        vocab::Yields,
    };

    use crate::peer::{NetPeer, name};

    /// What the peer of every stream sends.
    pub struct NetView {
        pub reads: Vec<&'static [u8]>,
    }

    /// The plain host, and the front deciding the route.
    pub struct NetProxy {
        pub host: NetPeer,
    }

    impl<'a> app::Module<'a> for NetProxy {
        type Vocab = Net;
        type View = &'a NetView;

        fn new(view: &'a NetView) -> Self {
            let host = NetPeer {
                reads: view.reads.iter().copied().collect(),
                ..Default::default()
            };

            Self { host }
        }
    }

    impl<V> Serve<Net, V> for NetProxy
    where
        V: NetIo + NetOpenIo + Yields<EnvGet>,
    {
        fn serve<B: HostBuffers>(&mut self, ask: NetYield, answer: Answer<'_, V, B>) {
            self.host.answer(ask, answer)
        }

        fn front(
            &self,
            io: Io<V>,
            ask: NetYield,
        ) -> Result<impl Future<Output = V::Output<'static>> + use<V>, NetYield> {
            match ask {
                NetYield::Connect(to) => {
                    Ok(async move { <V as Yields<NetConnect>>::reply(net_connect(io, to).await) })
                }
                ask => Err(ask),
            }
        }
    }

    /// Opens `to` directly, or through the proxy `PROXY` names.
    pub async fn net_connect<V>(io: Io<V>, to: NetConnectTo) -> Result<Handle, NetError>
    where
        V: NetOpenIo + Yields<EnvGet>,
    {
        let Ok(Some(proxy)) = io.env_get(String::from("PROXY")).await else {
            return io.open(to.endpoint, to.profile).await;
        };

        let endpoint = NetEndpoint::Tcp {
            host: proxy,
            port: 1080,
        };

        let handle = io.open(endpoint, to.profile).await?;
        let tunnel = format!("CONNECT {}\n", name(&to.endpoint));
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
    pub type Module<'a> = NetProxy;

    /// Its slot.
    pub type Slot = slot::Net;
}

/// An environment read from the configuration's own pairs.
mod env_map {
    use io_free::{
        app::{self, Serve},
        buffer::HostBuffers,
        env::EnvGet,
        pump::Answer,
        slot,
        vocab::Yields,
    };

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
            answer.reply(V::reply(Ok(value.map(|(_, value)| String::from(*value)))));
        }
    }

    /// The module `app!` reads.
    pub type Module<'a> = EnvMap<'a>;

    /// Its slot.
    pub type Slot = slot::Env;
}

/// An empty environment, built from nothing.
mod env_none {
    use io_free::{
        app::{self, Serve},
        buffer::HostBuffers,
        env::EnvGet,
        pump::Answer,
        slot,
        vocab::Yields,
    };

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
            answer.reply(V::reply(Ok(None)));
        }
    }

    /// The module `app!` reads.
    pub type Module<'a> = EnvNone;

    /// Its slot.
    pub type Slot = slot::Env;
}

/// Notifications pushed into a sink the configuration borrows, failing
/// when it has none.
mod notify_sink {
    use std::cell::RefCell;

    use io_free::{
        app::{self, Serve},
        buffer::HostBuffers,
        notify::{NotifySend, NotifySendError, NotifySendParams},
        pump::Answer,
        slot,
        vocab::Yields,
    };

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
        fn serve<B: HostBuffers>(&mut self, ask: NotifySendParams, answer: Answer<'_, V, B>) {
            let reply = match self.sink {
                Some(sink) => {
                    let shown = match &ask.sound_name {
                        Some(sound) => format!("{}: {} ({sound})", ask.summary, ask.body),
                        None => format!("{}: {}", ask.summary, ask.body),
                    };

                    sink.borrow_mut().push(shown);
                    Ok(())
                }
                None => Err(NotifySendError::Unavailable),
            };

            answer.reply(V::reply(reply));
        }
    }

    /// The module `app!` reads.
    pub type Module<'a> = NotifySink<'a>;

    /// Its slot.
    pub type Slot = slot::Notify;
}

/// A net module serving the whole `Net` group from one handle table:
/// streams and datagram sockets numbered by one counter, closed alike.
mod net_table {
    use io_free::{
        app::{self, Serve},
        buffer::HostBuffers,
        net::{
            connect::{NetConnect, NetOpen},
            datagram::{NetBind, NetBindData},
            tls::NetTlsAccept,
            wait::NetWait,
            *,
        },
        pump::Answer,
        slot,
        vocab::Yields,
    };

    /// What the host saw, and the handles it holds.
    #[derive(Default)]
    pub struct NetTable {
        pub seen: Vec<String>,
        pub open: Vec<u32>,
        next: u32,
    }

    impl NetTable {
        fn mint(&mut self) -> Handle {
            self.next += 1;
            self.open.push(self.next);
            Handle(self.next)
        }
    }

    impl app::Module<'_> for NetTable {
        type Vocab = Net;
        type View = ();

        fn new((): ()) -> Self {
            Self::default()
        }
    }

    impl<V> Serve<Net, V> for NetTable
    where
        V: NetIo + Yields<NetOpen> + Yields<NetBind> + Yields<NetTlsAccept> + Yields<NetWait>,
    {
        fn serve<B: HostBuffers>(&mut self, ask: NetYield, mut answer: Answer<'_, V, B>) {
            match ask {
                NetYield::Connect(_) => {
                    let handle = self.mint();
                    self.seen.push(format!("connect {}", handle.0));
                    answer.reply(<V as Yields<NetConnect>>::reply(Ok(handle)));
                }
                NetYield::Bind(local) => {
                    let handle = self.mint();
                    self.seen.push(format!("bind {}", handle.0));
                    let bound = NetBindData { handle, local };
                    answer.reply(<V as Yields<NetBind>>::reply(Ok(bound)));
                }
                NetYield::TlsAccept(params) => {
                    self.seen.push(format!("accept {}", params.handle.0));
                    answer.reply(<V as Yields<NetTlsAccept>>::reply(Ok(())));
                }
                NetYield::Wait(wait) => {
                    let handle = *wait.handles.as_slice().last().unwrap();
                    self.seen.push(format!("wait {}", handle.0));
                    let spare = answer.spare(handle).unwrap();
                    spare[..4].copy_from_slice(b"ping");
                    let from = "192.0.2.9:3478".parse().unwrap();
                    answer.received(handle, from, 4, Default::default());
                }
                NetYield::Close(handle) => {
                    self.seen.push(format!("close {}", handle.0));
                    self.open.retain(|open| *open != handle.0);
                    answer.buffers().remove(handle);
                    answer.reply(<V as Yields<NetClose>>::reply(Ok(())));
                }
                _ => panic!("unexpected network request"),
            }
        }
    }

    /// The module `app!` reads.
    pub type Module<'a> = NetTable;

    /// Its slot.
    pub type Slot = slot::Net;
}

mod whole {
    io_free::app! {
        net: crate::net_table;
    }
}

mod direct {
    io_free::app! {
        net: crate::net_proxy;
        env: crate::env_none;
    }
}

mod proxied {
    io_free::app! {
        net: crate::net_proxy;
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
        env::EnvGet,
        pump::Answer,
        slot,
        vocab::Yields,
    };

    use crate::env_map::EnvView;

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
            answer.reply(V::reply(Ok(value.map(|(_, value)| String::from(*value)))));
        }
    }

    /// The module `app!` reads.
    pub type Module<'a> = EnvShared;

    /// Its slot.
    pub type Slot = slot::Env;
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
    net: net_proxy::NetView,
    env: env_map::EnvView,
    notify: notify_sink::NotifyView<'s>,
}

impl AsRef<net_proxy::NetView> for Config<'_> {
    fn as_ref(&self) -> &net_proxy::NetView {
        &self.net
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
        net: net_proxy::NetView { reads },
        env: env_map::EnvView { vars },
        notify: notify_sink::NotifyView { sink },
    }
}

/// A library's session: connects, reads a greeting line, says hello,
/// closes. Bounded by what it asks, never by a catalogue.
async fn hello<V: NetIo>(io: Io<V>) -> Result<String, NetError> {
    let handle = connect(io).await?;
    let greeting = line(io, handle).await?;
    io.write(handle, &[b"HI\n"]).await?;
    io.close(handle).await?;
    Ok(greeting)
}

async fn connect<V: Yields<NetConnect>>(io: Io<V>) -> Result<Handle, NetError> {
    let endpoint = NetEndpoint::Tcp {
        host: String::from("example.org"),
        port: 143,
    };

    io.connect(endpoint, NetProfile(0)).await
}

async fn line<V: Yields<NetRead>>(io: Io<V>, handle: Handle) -> Result<String, NetError> {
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
        app.modules.net.host.seen,
        ["open example.org:143", "read 1", "write 1 HI", "close 1"],
    );
}

/// The front's own requests reach the catalogue: the environment module
/// answers its `EnvGet`, the plain host its `NetOpen` and the tunnel's
/// bytes. The greeting came in the proxy's read and reaches the session
/// through the lent buffer, with no second read.
#[test]
fn a_connect_goes_through_the_net_module_front() {
    let config = config(vec![b"OK\n* HELLO\n"], true, None);
    let mut app = proxied::App::new(&config);

    let greeting = app.run(hello).unwrap();

    assert_eq!(greeting, "* HELLO");
    assert_eq!(
        app.modules.net.host.seen,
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

    assert_eq!(direct.modules.net.host.seen, ["open example.org:143"]);
    assert_eq!(
        proxied.modules.net.host.seen,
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

    let notify = |io: Io<proxied::AppVocab>| io.notify_send(notification("Mail", "2 new"));

    app.run(notify).unwrap();
    app.run(notify).unwrap();

    assert_eq!(*sink.borrow(), ["Mail: 2 new", "Mail: 2 new"]);
}

/// The sound a notification asks reaches its module.
#[test]
fn a_notification_carries_its_sound_name() {
    let sink = RefCell::new(Vec::new());
    let config = config(Vec::new(), false, Some(&sink));
    let mut app = proxied::App::new(&config);

    let alarm = NotifySendParams {
        sound_name: Some(String::from("alarm-clock-elapsed")),
        ..notification("Alarm", "Standup")
    };

    app.run(|io| io.notify_send(alarm)).unwrap();

    assert_eq!(*sink.borrow(), ["Alarm: Standup (alarm-clock-elapsed)"]);
}

#[test]
fn a_notification_without_service_fails_and_the_coroutine_goes_on() {
    let config = config(Vec::new(), false, None);
    let mut app = proxied::App::new(&config);

    let (notified, after) = app.run(|io| async move {
        let notified = io.notify_send(notification("Mail", "")).await;
        let after = io.env_get(String::from("PROXY")).await;
        (notified, after)
    });

    let err = notified.unwrap_err();
    assert!(matches!(err, NotifySendError::Unavailable));
    assert_eq!(err.to_string(), "No notification service on the host");
    assert!(err.source().is_none());
    assert_eq!(after, Ok(None));
}

#[test]
fn a_notification_failure_keeps_the_host_error_whole() {
    let err = NotifySendError::failed(std::io::Error::other("no bus"));

    assert_eq!(err.to_string(), "Notification request failed");
    assert_eq!(err.source().unwrap().to_string(), "no bus");
}

/// Every module borrows nothing: the catalogue still takes the
/// configuration's lifetime, and any configuration builds it.
#[test]
fn a_catalogue_borrowing_nothing_builds_from_any_configuration() {
    let mut app = bare::App::new(&());
    let value = app.run(|io| io.env_get(String::from("HOME")));
    assert_eq!(value, Ok(None));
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

    let value = app.run(|io| io.env_get(String::from("PROXY")));
    assert_eq!(value, Ok(Some(String::from("proxy.test"))));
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
        let proxy = io.env_get(String::from("PROXY")).await.unwrap().unwrap();
        io.notify_send(notification("Proxy", &proxy)).await
    })
    .unwrap();

    assert_eq!(*sink.borrow(), ["Proxy: proxy.test"]);
}

#[test]
fn an_environment_variable_not_unicode_shows_why() {
    let err = EnvGetError::NotUnicode;
    assert_eq!(err.to_string(), "Environment variable is not valid Unicode");
}

/// A host panicking mid-read drops the run: the stream is out of step,
/// refused unseen by the host, until `App::close` clears it.
#[test]
fn closing_a_stream_clears_its_out_of_step_mark() {
    let config = config(Vec::new(), false, None);
    let mut app = direct::App::new(&config);
    let handle = app.run(connect).unwrap();

    let unwound = panic::catch_unwind(AssertUnwindSafe(|| app.run(|io| line(io, handle))));
    assert!(unwound.is_err());
    assert!(app.buffers.out_of_step(handle));

    let err = app.run(|io| line(io, handle)).unwrap_err();
    let source = err.source().unwrap();
    assert_eq!(source.downcast_ref::<NetOutOfStep>(), Some(&NetOutOfStep));

    app.close(handle).unwrap();
    assert!(!app.buffers.out_of_step(handle));

    app.modules.net.host.reads = VecDeque::from([b"* BACK\n".as_slice()]);
    let greeting = app.run(|io| line(io, handle)).unwrap();

    assert_eq!(greeting, "* BACK");
    assert_eq!(
        app.modules.net.host.seen,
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
    assert!(matches!(err, NetError::BufferFull(_)));
}

/// Streams, datagram sockets, TLS accept and the wait all reach the one net
/// module: a socket gets the next number of the same table, and `NetClose`
/// closes either kind.
#[test]
fn one_net_module_owns_streams_and_sockets() {
    use io_free::net::wait::{NetHandles, NetWaitFor, NetWoken};

    let mut app = whole::App::new(&());

    let datagram = app.run(|io| async move {
        let stream = connect(io).await?;
        let socket = io.bind("0.0.0.0:0".parse().unwrap()).await?.handle;
        io.tls_accept(stream, Vec::new()).await?;

        let mut handles = NetHandles::one(stream);
        handles.push(socket);
        let wait = NetWaitFor {
            handles,
            ..Default::default()
        };

        let datagram = io
            .wait(wait, |wake| match wake.woken {
                NetWoken::Datagram { view, .. } => view.data().to_vec(),
                _ => Vec::new(),
            })
            .await?;

        io.close(socket).await?;
        io.close(stream).await?;
        Ok::<_, NetError>(datagram)
    });

    assert_eq!(datagram.unwrap(), b"ping");
    assert!(app.modules.net.open.is_empty());
    assert_eq!(
        app.modules.net.seen,
        [
            "connect 1",
            "bind 2",
            "accept 1",
            "wait 2",
            "close 2",
            "close 1"
        ],
    );
}

io_free::vocab! {
    Inner, InnerYield, InnerOutput {
        Open(io_free::net::connect::NetOpen),
        Env(io_free::env::EnvGet),
        Notify(io_free::notify::NotifySend),
    }
}

/// A layer run on the catalogue passes opens, environment reads and
/// notifications down as they are.
#[test]
fn a_layer_forwards_the_new_requests_into_the_catalogue() {
    use std::pin::pin;

    use io_free::pump::{Pump, PumpState};

    let sink = RefCell::new(Vec::new());
    let config = config(Vec::new(), true, Some(&sink));
    let mut app = proxied::App::new(&config);

    let inner = |io: Io<Inner>| async move {
        let handle = io.open(NetEndpoint::Unix(String::from("/run/x")), NetProfile(0));
        let handle = handle.await.unwrap();
        let proxy = io.env_get(String::from("PROXY")).await;
        io.notify_send(notification("Open", &format!("{handle:?}")))
            .await
            .unwrap();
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

    assert_eq!(proxy, Ok(Some(String::from("proxy.test"))));
    assert_eq!(app.modules.net.host.seen, ["open unix"]);
    assert_eq!(*sink.borrow(), ["Open: Handle(1)"]);
}
