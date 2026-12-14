//! # Application catalogue
//!
//! What a module is ([`Module`]) and serves ([`Serve`], [`ServeAsync`]),
//! and the macros declaring an application's flat catalogue of modules,
//! [`app!`](crate::app!) and [`app_async!`](crate::app_async!).
//!
//! A module is plain Rust: it implements [`Module`] and [`Serve`] (or
//! [`ServeAsync`]), and the Rust module holding it exports two aliases the
//! catalogue reads, the slot written only there ([`slot`](crate::slot)):
//!
//! ```rust,ignore
//! pub type Module<'a> = NetModule<'a>;
//! pub type Slot = io_net::NetSlot;
//! ```
//!
//! A module may answer through a coroutine of its own ([`Serve::front`]),
//! run in a nested pump dispatched by the same catalogue over the read
//! buffers lent by the outer answer. Every request goes through its
//! module's front, at any depth: a front asks a lower request its module
//! serves plainly, such as io-net's `NetOpen` for a `NetConnect`, never the
//! one it fronts, or it nests itself until the stack overflows.

use core::future::{Future, Pending};

use alloc::{boxed::Box, sync::Arc};

use crate::{buffer::HostBuffers, io::Io, pump::Answer, vocab::Vocab};

/// The capacity each stream's read buffer of an `App` starts with.
pub const READ_CAPACITY: usize = 4 * 1024;

/// The most each stream's read buffer of an `App` grows to, unless the
/// application sizes `App::buffers` itself.
pub const READ_LIMIT: usize = 1024 * 1024;

/// A module of a catalogue, filling the slot exported beside it as `Slot`.
pub trait Module<'a>: Sized {
    /// What it serves: a request, or a group such as io-net's `Net`.
    type Vocab: Vocab;

    /// What it is built from: `Arc<View>` for a view the application's
    /// configuration shares (`AsRef<Arc<View>>`), `&'a View` for one it
    /// lends (`AsRef<View>`), `()` for nothing.
    ///
    /// A module owning its view leaves the `App` free of the configuration's
    /// borrow: an `App<'static>` is built from a configuration living less.
    type View;

    /// Builds the module.
    fn new(view: Self::View) -> Self;
}

/// A module's [`Module::View`], taken from the application's configuration
/// borrowed for `'c`.
pub trait FromConfig<'c, C: ?Sized> {
    /// Takes the view out of `config`.
    fn from_config(config: &'c C) -> Self;
}

/// No view: any configuration builds it.
impl<'c, C: ?Sized> FromConfig<'c, C> for () {
    fn from_config(_: &'c C) -> Self {}
}

/// A borrowed view: the configuration projects onto it, for as long as
/// the module borrows it at most.
impl<'a, 'c: 'a, C, T> FromConfig<'c, C> for &'a T
where
    C: ?Sized + AsRef<T>,
    T: ?Sized,
{
    fn from_config(config: &'c C) -> Self {
        config.as_ref()
    }
}

/// A shared view: the configuration's `Arc`, cloned, so the module borrows
/// nothing.
impl<'c, C, T> FromConfig<'c, C> for Arc<T>
where
    C: ?Sized + AsRef<Arc<T>>,
    T: ?Sized,
{
    fn from_config(config: &'c C) -> Self {
        Arc::clone(config.as_ref())
    }
}

/// The vocabulary module `M` serves.
pub type VocabOf<'a, M> = <M as Module<'a>>::Vocab;

/// The box a nested front run of [`app_async!`](crate::app_async!) is
/// pinned in, so that an application need not name `alloc`.
#[doc(hidden)]
pub type Boxed<T> = Box<T>;

/// A module answers `Q`, a request or a group, for the vocabulary `V`,
/// blocking.
pub trait Serve<Q: Vocab, V: Vocab> {
    /// Answers `ask` through `answer`, once.
    fn serve<B: HostBuffers>(&mut self, ask: Q::Yield, answer: Answer<'_, V, B>);

    /// The coroutine answering `ask`, or `ask` back for [`Self::serve`].
    ///
    /// None by default. The coroutine borrows nothing of the module: the
    /// catalogue runs it while every module, this one included, may be
    /// asked.
    fn front(
        &self,
        io: Io<V>,
        ask: Q::Yield,
    ) -> Result<impl Future<Output = V::Output<'static>> + use<Self, Q, V>, Q::Yield> {
        let _ = io;
        Err::<Pending<V::Output<'static>>, _>(ask)
    }
}

/// A module answers `Q`, a request or a group, for the vocabulary `V`,
/// asynchronously.
///
/// A plain `async fn`: only the catalogue calls it, on concrete types, so
/// the future's `Send` is seen through; a `+ Send` here would bound every
/// host's buffers.
#[allow(async_fn_in_trait)]
pub trait ServeAsync<Q: Vocab, V: Vocab> {
    /// Answers `ask` through `answer`, once.
    async fn serve<B: HostBuffers>(&mut self, ask: Q::Yield, answer: Answer<'_, V, B>);

    /// The coroutine answering `ask`, or `ask` back for [`Self::serve`], as
    /// [`Serve::front`].
    fn front(
        &self,
        io: Io<V>,
        ask: Q::Yield,
    ) -> Result<impl Future<Output = V::Output<'static>> + use<Self, Q, V>, Q::Yield> {
        let _ = io;
        Err::<Pending<V::Output<'static>>, _>(ask)
    }
}

/// An application's vocabulary holding a module in slot `S`, written by the
/// catalogue per module.
pub trait Slot<S>: Vocab {
    /// What that module serves.
    type Vocab: Vocab;

    /// Puts the module's request in the application's sum.
    fn wrap(ask: <Self::Vocab as Vocab>::Yield) -> Self::Yield;

    /// Takes the module's output out of the application's sum.
    fn unwrap<'a>(reply: Self::Output<'a>) -> Option<<Self::Vocab as Vocab>::Output<'a>>;

    /// Puts the module's output in the application's sum.
    fn reply<'a>(reply: <Self::Vocab as Vocab>::Output<'a>) -> Self::Output<'a>;

    /// Takes the module's request out of the application's sum.
    fn take(ask: Self::Yield) -> Result<<Self::Vocab as Vocab>::Yield, Self::Yield>;
}

/// Declares an application's flat catalogue, one module per line, run
/// blocking ([`Run`](crate::run::Run)).
///
/// Each path names a Rust module exporting `Module<'a>` and `Slot`.
/// Generates `App<'a>` (the modules and the read buffers), `AppModules`,
/// the vocabulary `AppVocab` with its sums `AppYield` and `AppOutput`,
/// `App::new(&config)`, `App::with_buffers` and its `AppWithBuffers`, and
/// `Run` for both. A stream is closed by running its close,
/// `app.run(|io| io.close(handle))`: the pump forgets its buffer.
///
/// An application holds one `App` for as long as its sessions, by default:
/// its modules own their views, and its buffers keep each stream's unread
/// bytes and out-of-step mark from one run to the next. A module borrowing
/// a resource for one call only forces an `App` per call while the streams
/// outlive it, as in a binding leaving the I/O to the host language, whose
/// transport is lent for one native call. The session then keeps the read
/// buffers and runs each call's `App` over them (`App::with_buffers`):
/// nothing moves, so a run cut off (a panic, a dropped future) marks the
/// session's buffers, the `App`'s own untouched. Commands typed on
/// `AppWithBuffers` keep the `App`'s own buffers out of their reach.
///
/// ```rust,ignore
/// let mut buffers = ReadBuffers::new(READ_CAPACITY, READ_LIMIT);
///
/// for transport in calls {
///     let mut app = App::new(&transport);
///     app.with_buffers(&mut buffers).imap_noop(handle)?;
/// }
/// ```
///
/// A line may start with one `#[cfg(..)]`, so that one catalogue follows
/// the application's features: gated out, the line adds no variant, field,
/// slot or bound, and its path is never read. A field still names one line:
/// a module picked by feature is a Rust module re-exporting the right
/// `Module` and `Slot` under cfgs of its own. A gated line's path is read
/// from a child module glob-importing the invoking one: a `crate::` path, an
/// extern crate or a name of the invoking module resolves there, a `self::`
/// or `super::` path or a module local to a function body does not.
///
/// ```rust,ignore
/// use io_free::app;
///
/// app! {
///     #[cfg(feature = "imap")]
///     net: io_net_std;
///     env: io_env_std;
///     #[cfg(any(feature = "imap", feature = "smtp"))]
///     random: io_random_std;
/// }
/// ```
#[macro_export]
macro_rules! app {
    ($($(#[cfg($c:meta)])? $f:ident : $($p:ident)::+ ;)+) => {
        $crate::app!(@catalogue $($(#[cfg($c)])? $f: $($p)::+;)+);
        $crate::app!(@blocking $($(#[cfg($c)])? $f: $($p)::+;)+);
    };
    (@view [] $f:ident $a:lifetime $($p:ident)::+) => {
        <$($p)::+::Module<$a> as $crate::app::Module<$a>>::View
    };
    (@view [$c:meta] $f:ident $a:lifetime $($p:ident)::+) => {
        __app_views::$f::View<$a>
    };
    (@view_module [] $f:ident $($p:ident)::+) => {};
    (@view_module [$c:meta] $f:ident $($p:ident)::+) => {
        pub mod $f {
            #[allow(unused_imports)]
            use super::super::*;

            #[cfg($c)]
            pub type View<'a> = <$($p)::+::Module<'a> as $crate::app::Module<'a>>::View;

            #[cfg(not($c))]
            pub type View<'a> = ();
        }
    };
    (@catalogue $($(#[cfg($c:meta)])? $f:ident : $($p:ident)::+ ;)+) => {
        $(
            $(#[cfg($c)])?
            const _: () = {
                #[allow(unused_imports)]
                use $($p)::+::{Module as _, Slot as _};
            };
        )+

        /// The view of each gated line, `()` when gated out.
        ///
        /// A `where` predicate takes no `#[cfg]`: `App::new` bounds this
        /// alias instead, which always exists.
        #[doc(hidden)]
        mod __app_views {
            $(
                $crate::app!(@view_module [$($c)?] $f $($p)::+);
            )+
        }

        /// The application's vocabulary.
        pub struct AppVocab;

        /// Every request of the application, one variant per module.
        #[allow(non_camel_case_types, missing_docs)]
        pub enum AppYield {
            $(
                $(#[cfg($c)])?
                $f(
                    <$crate::app::VocabOf<'static, $($p)::+::Module<'static>>
                        as $crate::vocab::Vocab>::Yield,
                ),
            )+
        }

        /// Every output of the application, one variant per module.
        #[allow(non_camel_case_types, missing_docs)]
        pub enum AppOutput<'o> {
            $(
                $(#[cfg($c)])?
                $f(
                    <$crate::app::VocabOf<'static, $($p)::+::Module<'static>>
                        as $crate::vocab::Vocab>::Output<'o>,
                ),
            )+
            #[doc(hidden)]
            __Never(::core::convert::Infallible, ::core::marker::PhantomData<&'o ()>),
        }

        impl $crate::vocab::Vocab for AppVocab {
            type Yield = AppYield;
            type Output<'o> = AppOutput<'o>;

            fn unread_handles(ask: &AppYield) -> &[$crate::buffer::Handle] {
                match *ask {
                    $(
                        $(#[cfg($c)])?
                        AppYield::$f(ref ask) => <
                            $crate::app::VocabOf<'static, $($p)::+::Module<'static>>
                                as $crate::vocab::Vocab
                        >::unread_handles(ask),
                    )+
                }
            }

            fn handles(ask: &AppYield) -> &[$crate::buffer::Handle] {
                match *ask {
                    $(
                        $(#[cfg($c)])?
                        AppYield::$f(ref ask) => <
                            $crate::app::VocabOf<'static, $($p)::+::Module<'static>>
                                as $crate::vocab::Vocab
                        >::handles(ask),
                    )+
                }
            }

            fn closes(ask: &AppYield) -> ::core::option::Option<$crate::buffer::Handle> {
                match *ask {
                    $(
                        $(#[cfg($c)])?
                        AppYield::$f(ref ask) => <
                            $crate::app::VocabOf<'static, $($p)::+::Module<'static>>
                                as $crate::vocab::Vocab
                        >::closes(ask),
                    )+
                }
            }

            #[allow(unused_variables)]
            fn refuse(
                ask: &AppYield,
                why: $crate::pump::Refused,
            ) -> ::core::option::Option<AppOutput<'static>> {
                match *ask {
                    $(
                        $(#[cfg($c)])?
                        AppYield::$f(ref ask) => <
                            $crate::app::VocabOf<'static, $($p)::+::Module<'static>>
                                as $crate::vocab::Vocab
                        >::refuse(ask, why).map(AppOutput::$f),
                    )+
                }
            }
        }

        $(
            $(#[cfg($c)])?
            impl $crate::app::Slot<$($p)::+::Slot> for AppVocab {
                type Vocab = $crate::app::VocabOf<'static, $($p)::+::Module<'static>>;

                fn wrap(
                    ask: <$crate::app::VocabOf<'static, $($p)::+::Module<'static>>
                        as $crate::vocab::Vocab>::Yield,
                ) -> AppYield {
                    AppYield::$f(ask)
                }

                #[allow(unreachable_patterns)]
                fn unwrap<'o>(
                    reply: <AppVocab as $crate::vocab::Vocab>::Output<'o>,
                ) -> ::core::option::Option<
                    <$crate::app::VocabOf<'static, $($p)::+::Module<'static>>
                        as $crate::vocab::Vocab>::Output<'o>,
                > {
                    match reply {
                        AppOutput::$f(reply) => ::core::option::Option::Some(reply),
                        _ => ::core::option::Option::None,
                    }
                }

                fn reply<'o>(
                    reply: <$crate::app::VocabOf<'static, $($p)::+::Module<'static>>
                        as $crate::vocab::Vocab>::Output<'o>,
                ) -> AppOutput<'o> {
                    AppOutput::$f(reply)
                }

                #[allow(unreachable_patterns)]
                fn take(
                    ask: AppYield,
                ) -> ::core::result::Result<
                    <$crate::app::VocabOf<'static, $($p)::+::Module<'static>>
                        as $crate::vocab::Vocab>::Yield,
                    AppYield,
                > {
                    match ask {
                        AppYield::$f(ask) => ::core::result::Result::Ok(ask),
                        ask => ::core::result::Result::Err(ask),
                    }
                }
            }
        )+

        impl<Q> $crate::vocab::Yields<Q> for AppVocab
        where
            Q: $crate::slot::Route,
            AppVocab: $crate::app::Slot<Q::Slot>,
            <AppVocab as $crate::app::Slot<Q::Slot>>::Vocab: $crate::vocab::Yields<Q>,
        {
            fn wrap(ask: Q::Params) -> AppYield {
                <AppVocab as $crate::app::Slot<Q::Slot>>::wrap(
                    <<AppVocab as $crate::app::Slot<Q::Slot>>::Vocab
                        as $crate::vocab::Yields<Q>>::wrap(ask),
                )
            }

            fn unwrap<'o>(
                reply: <AppVocab as $crate::vocab::Vocab>::Output<'o>,
            ) -> ::core::option::Option<Q::Output<'o>> {
                <AppVocab as $crate::app::Slot<Q::Slot>>::unwrap(reply).and_then(
                    <<AppVocab as $crate::app::Slot<Q::Slot>>::Vocab
                        as $crate::vocab::Yields<Q>>::unwrap,
                )
            }

            fn reply<'o>(reply: Q::Output<'o>) -> AppOutput<'o> {
                <AppVocab as $crate::app::Slot<Q::Slot>>::reply(
                    <<AppVocab as $crate::app::Slot<Q::Slot>>::Vocab
                        as $crate::vocab::Yields<Q>>::reply(reply),
                )
            }

            fn take(ask: AppYield) -> ::core::result::Result<Q::Params, AppYield> {
                let ask = <AppVocab as $crate::app::Slot<Q::Slot>>::take(ask)?;
                <<AppVocab as $crate::app::Slot<Q::Slot>>::Vocab
                    as $crate::vocab::Yields<Q>>::take(ask)
                    .map_err(<AppVocab as $crate::app::Slot<Q::Slot>>::wrap)
            }
        }

        /// The modules of the catalogue, one field per line.
        pub struct AppModules<'a> {
            $(
                $(#[cfg($c)])?
                #[allow(missing_docs)]
                pub $f: $($p)::+::Module<'a>,
            )+
            lifetime: ::core::marker::PhantomData<&'a ()>,
        }

        /// The application: its modules and the read buffers.
        pub struct App<'a> {
            /// The modules, each built from its view of the configuration.
            pub modules: AppModules<'a>,
            /// One read buffer per stream, from io-free's `READ_CAPACITY`
            /// up to its `READ_LIMIT`, unless replaced before a run.
            pub buffers: $crate::buffer::ReadBuffers,
        }

        impl<'a> App<'a> {
            /// Builds every module from its view of `config`.
            ///
            /// A module owning its view borrows nothing of `config`: an
            /// `App` of such modules outlives it.
            #[allow(unused_variables)]
            pub fn new<'c, C>(config: &'c C) -> Self
            where
                C: ?Sized,
                $(
                    $crate::app!(@view [$($c)?] $f 'a $($p)::+):
                        $crate::app::FromConfig<'c, C>,
                )+
            {
                Self {
                    modules: AppModules {
                        $(
                            $(#[cfg($c)])?
                            $f:<$($p)::+::Module<'a> as $crate::app::Module<'a>>::new(
                                $crate::app::FromConfig::from_config(config),
                            ),
                        )+
                        lifetime: ::core::marker::PhantomData,
                    },
                    buffers: $crate::buffer::ReadBuffers::new(
                        $crate::app::READ_CAPACITY,
                        $crate::app::READ_LIMIT,
                    ),
                }
            }

            /// The modules over `buffers` in place of the `App`'s own, for a
            /// session whose streams outlive the `App`: what a run leaves in
            /// them stays with the session, a run cut off included.
            pub fn with_buffers<'r>(
                &'r mut self,
                buffers: &'r mut $crate::buffer::ReadBuffers,
            ) -> AppWithBuffers<'r, 'a> {
                AppWithBuffers {
                    modules: &mut self.modules,
                    buffers,
                }
            }
        }

        /// The modules of an `App` over read buffers its caller keeps
        /// (`App::with_buffers`), the `App`'s own out of reach.
        pub struct AppWithBuffers<'r, 'a> {
            /// The `App`'s modules.
            pub modules: &'r mut AppModules<'a>,
            /// The caller's read buffers, one per stream.
            pub buffers: &'r mut $crate::buffer::ReadBuffers,
        }
    };
    (@blocking $($(#[cfg($c:meta)])? $f:ident : $($p:ident)::+ ;)+) => {
        impl<'a> AppModules<'a> {
            #[allow(unused_variables)]
            fn dispatch(
                &mut self,
                ask: AppYield,
                answer: $crate::pump::Answer<'_, AppVocab, &mut $crate::buffer::ReadBuffers>,
            ) {
                match ask {
                    $(
                        $(#[cfg($c)])?
                        AppYield::$f(ask) => {
                            let front = <
                                $($p)::+::Module<'a> as $crate::app::Serve<
                                    $crate::app::VocabOf<'a, $($p)::+::Module<'a>>,
                                    AppVocab,
                                >
                            >::front(&self.$f, $crate::io::Io::new(), ask);

                            match front {
                                ::core::result::Result::Ok(coroutine) => {
                                    let coroutine = ::core::pin::pin!(coroutine);
                                    let mut answer = answer;
                                    let output = self.nested(coroutine, &mut **answer.buffers());
                                    answer.reply(output);
                                }
                                ::core::result::Result::Err(ask) => <
                                    $($p)::+::Module<'a> as $crate::app::Serve<
                                        $crate::app::VocabOf<'a, $($p)::+::Module<'a>>,
                                        AppVocab,
                                    >
                                >::serve(&mut self.$f, ask, answer),
                            }
                        }
                    )+
                }
            }

            #[allow(dead_code)]
            fn nested(
                &mut self,
                coroutine: ::core::pin::Pin<
                    &mut (dyn ::core::future::Future<Output = AppOutput<'static>> + '_)
                >,
                buffers: &mut $crate::buffer::ReadBuffers,
            ) -> AppOutput<'static> {
                let modules = self;
                $crate::run::Run::pump(&mut AppWithBuffers { modules, buffers }, coroutine)
            }
        }

        impl<'a> $crate::run::Run for AppWithBuffers<'_, 'a> {
            type Vocab = AppVocab;

            fn pump<T>(
                &mut self,
                coroutine: ::core::pin::Pin<&mut (dyn ::core::future::Future<Output = T> + '_)>,
            ) -> T {
                let Self { modules, buffers } = self;
                let mut pump = $crate::pump::Pump::<AppVocab, _, _>::new(coroutine, &mut **buffers);

                loop {
                    match pump.resume() {
                        $crate::pump::PumpState::Yielded { request, answer } => {
                            modules.dispatch(request, answer);
                        }
                        $crate::pump::PumpState::Complete(output) => break output,
                    }
                }
            }
        }

        impl<'a> $crate::run::Run for App<'a> {
            type Vocab = AppVocab;

            fn pump<T>(
                &mut self,
                coroutine: ::core::pin::Pin<&mut (dyn ::core::future::Future<Output = T> + '_)>,
            ) -> T {
                let Self { modules, buffers } = self;
                $crate::run::Run::pump(&mut AppWithBuffers { modules, buffers }, coroutine)
            }
        }
    };
    (@async $($(#[cfg($c:meta)])? $f:ident : $($p:ident)::+ ;)+) => {
        impl<'a> AppWithBuffers<'_, 'a> {
            async fn pump<T>(
                &mut self,
                coroutine: ::core::pin::Pin<
                    &mut (dyn ::core::future::Future<Output = T> + ::core::marker::Send + '_)
                >,
            ) -> T {
                let Self { modules, buffers } = self;
                let mut pump = $crate::pump::Pump::<AppVocab, _, _>::new(coroutine, &mut **buffers);

                loop {
                    let (request, answer) = match pump.resume() {
                        $crate::pump::PumpState::Yielded { request, answer } => (request, answer),
                        $crate::pump::PumpState::Complete(output) => break output,
                    };

                    modules.dispatch(request, answer).await;
                }
            }
        }

        impl<'a> AppModules<'a> {
            #[allow(unused_variables)]
            async fn dispatch(
                &mut self,
                ask: AppYield,
                answer: $crate::pump::Answer<'_, AppVocab, &mut $crate::buffer::ReadBuffers>,
            ) {
                match ask {
                    $(
                        $(#[cfg($c)])?
                        AppYield::$f(ask) => {
                            let front = <
                                $($p)::+::Module<'a> as $crate::app::ServeAsync<
                                    $crate::app::VocabOf<'a, $($p)::+::Module<'a>>,
                                    AppVocab,
                                >
                            >::front(&self.$f, $crate::io::Io::new(), ask);

                            match front {
                                ::core::result::Result::Ok(coroutine) => {
                                    let mut answer = answer;
                                    let output = self
                                        .nested(coroutine, &mut **answer.buffers())
                                        .await;
                                    answer.reply(output);
                                }
                                ::core::result::Result::Err(ask) => {
                                    <
                                        $($p)::+::Module<'a> as $crate::app::ServeAsync<
                                            $crate::app::VocabOf<'a, $($p)::+::Module<'a>>,
                                            AppVocab,
                                        >
                                    >::serve(&mut self.$f, ask, answer)
                                    .await
                                }
                            }
                        }
                    )+
                }
            }

            #[allow(dead_code)]
            fn nested<'b, C>(
                &'b mut self,
                coroutine: C,
                buffers: &'b mut $crate::buffer::ReadBuffers,
            ) -> ::core::pin::Pin<
                $crate::app::Boxed<
                    dyn ::core::future::Future<Output = AppOutput<'static>>
                        + ::core::marker::Send
                        + 'b,
                >,
            >
            where
                C: ::core::future::Future<Output = AppOutput<'static>>
                    + ::core::marker::Send
                    + 'b,
            {
                $crate::app::Boxed::pin(async move {
                    let coroutine = ::core::pin::pin!(coroutine);
                    let modules = self;
                    AppWithBuffers { modules, buffers }.pump(coroutine).await
                })
            }
        }

        impl<'a> $crate::run::RunAsync for AppWithBuffers<'_, 'a> {
            type Vocab = AppVocab;

            fn run<F, Fut>(
                &mut self,
                f: F,
            ) -> impl ::core::future::Future<Output = Fut::Output> + ::core::marker::Send
            where
                F: FnOnce($crate::io::Io<AppVocab>) -> Fut,
                Fut: ::core::future::Future + ::core::marker::Send,
            {
                let coroutine = f($crate::io::Io::new());

                async move {
                    let coroutine = ::core::pin::pin!(coroutine);
                    self.pump(coroutine).await
                }
            }
        }

        impl<'a> $crate::run::RunAsync for App<'a> {
            type Vocab = AppVocab;

            fn run<F, Fut>(
                &mut self,
                f: F,
            ) -> impl ::core::future::Future<Output = Fut::Output> + ::core::marker::Send
            where
                F: FnOnce($crate::io::Io<AppVocab>) -> Fut,
                Fut: ::core::future::Future + ::core::marker::Send,
            {
                let coroutine = f($crate::io::Io::new());

                async move {
                    let coroutine = ::core::pin::pin!(coroutine);
                    let Self { modules, buffers } = self;
                    AppWithBuffers { modules, buffers }.pump(coroutine).await
                }
            }
        }
    };
}

/// Declares an application's flat catalogue as [`app!`](crate::app!) does,
/// `#[cfg]` lines included, run asynchronously
/// ([`RunAsync`](crate::run::RunAsync)), `App` and `AppWithBuffers` alike:
/// a run dropped mid-command marks the buffers it ran over.
///
/// Every module implements [`ServeAsync`],
/// and each front run is boxed once: the nested dispatch is a recursive
/// future.
///
/// ```rust,ignore
/// use io_free::app_async;
///
/// app_async! {
///     net: io_net_tokio;
///     env: io_env_std;
/// }
/// ```
#[macro_export]
macro_rules! app_async {
    ($($(#[cfg($c:meta)])? $f:ident : $($p:ident)::+ ;)+) => {
        $crate::app!(@catalogue $($(#[cfg($c)])? $f: $($p)::+;)+);
        $crate::app!(@async $($(#[cfg($c)])? $f: $($p)::+;)+);
    };
}

#[cfg(test)]
mod tests {
    use crate::run::Run;

    /// A catalogue whose every line is gated out, its `with_buffers` left
    /// unused.
    #[allow(dead_code)]
    mod gated_out {
        app! {
            #[cfg(any())]
            env: crate::unbuilt;
        }
    }

    /// A catalogue gated out whole builds from anything and runs a
    /// coroutine asking nothing.
    #[test]
    fn a_catalogue_gated_out_whole_runs_what_asks_nothing() {
        let mut app = gated_out::App::new(&());
        assert_eq!(app.run(|_| async { 7 }), 7);
    }
}
