//! # Requests and vocabularies
//!
//! What a coroutine asks, and the sums of requests an application's host
//! answers.

use crate::net::{Handle, ReadView};

/// A request kind: what is asked, what comes back.
///
/// A request the pump may answer from bytes it already holds (a wait) names
/// the streams it looks at with [`Self::unread_handles`] and builds that
/// answer with [`Self::wake`]; any other request keeps both defaults.
pub trait Request: 'static {
    /// What the coroutine yields, owning its data: the host may keep it.
    type Params: 'static;

    /// What the host replies with, possibly borrowing its buffers.
    type Output<'a>;

    /// The handles whose unread bytes answer `r#yield` at once: the pump looks
    /// at them, in order, before handing it to the host. None by default.
    fn unread_handles(ask: &Self::Params) -> &[Handle] {
        let _ = ask;
        &[]
    }

    /// The reply to a request the pump answers from the unread bytes of
    /// `handle`, one of its [`Self::unread_handles`].
    ///
    /// Called only for a handle `unread_handles` gave, so a request keeping
    /// its default of none is never woken: the default panics, for a
    /// request overriding `unread_handles` alone.
    fn wake<'a>(handle: Handle, view: ReadView<'a>) -> Self::Output<'a> {
        let _ = (handle, view);
        panic!("a request with unread handles must implement wake")
    }

    /// The reply refusing the request on a stream out of step, for a
    /// request touching a stream; `None`, the default, for any other.
    ///
    /// A pump started on buffers out of step
    /// ([`HostBuffers::out_of_step`](crate::buffer::HostBuffers::out_of_step))
    /// answers it itself, unseen by the host: a reply of the run dropped
    /// before may still be on the stream.
    fn refuse<'a>() -> Option<Self::Output<'a>> {
        None
    }
}

/// An application's whole vocabulary: its sums of requests and of replies.
pub trait Vocab: Sized + 'static {
    /// The sum of every request yielded to the host, owning its data.
    type Yield: 'static;

    /// The sum of every reply of the host.
    type Output<'a>;

    /// The handles a pump looks at before handing `r#yield` to the host
    /// ([`Request::unread_handles`] of the request it holds).
    ///
    /// `vocab!` generates it: for a vocabulary whose requests all keep the
    /// default, it is empty whatever the request, and costs the pump
    /// nothing.
    fn unread_handles(ask: &Self::Yield) -> &[Handle];

    /// The reply a pump out of step answers `r#yield` with, unseen by the
    /// host ([`Request::refuse`] of the request it holds), `None` for a
    /// request touching no stream.
    ///
    /// `vocab!` generates it.
    fn refuse(ask: &Self::Yield) -> Option<Self::Output<'static>>;
}

/// The host answers `Q` itself: it travels in the vocabulary's sums.
pub trait Yields<Q: Request>: Vocab {
    /// Puts a request in the sum.
    fn wrap(ask: Q::Params) -> Self::Yield;

    /// Takes an output out of the sum.
    fn unwrap<'a>(reply: Self::Output<'a>) -> Option<Q::Output<'a>>;

    /// Puts an output in the sum.
    fn reply<'a>(reply: Q::Output<'a>) -> Self::Output<'a>;

    /// Takes a request out of the sum, or gives the sum back: for a layer
    /// answering some requests itself and passing the others on.
    fn take(ask: Self::Yield) -> Result<Q::Params, Self::Yield>;
}

/// Generates an application's vocabulary and its yield and output sums.
///
/// Each entry is a request kind the host answers in its match, or
/// `Name(group path)` embedding a group's sum in one variant, `path` being the
/// group's macro ([`net_group!`](crate::net_group),
/// [`datagram_group!`](crate::datagram_group),
/// [`fs_group!`](crate::fs_group)), which names the group's sums (`@yield`,
/// `@output`) and embeds its requests (`@embed`).
///
/// It implements [`Yields`] for each request, `take` included, so that a
/// layer picks out the requests it answers itself, through a group's
/// variant too.
///
/// A layer running others over this vocabulary in its own
/// [`Pump`](crate::pump::Pump) answers the requests it handles (such as reads
/// and writes, ciphered below) and passes the others down with the request
/// sum's `forward` method, generated when no entry is a group, along with
/// [`Relay`](crate::forward::Relay) for a layer generic over the vocabulary.
///
/// Entries take attributes, `#[cfg]` included; with every entry gated out, the
/// vocabulary is empty, and so is the host's match.
///
/// ```rust,ignore
/// vocab! {
///     App, AppYield, AppOutput {
///         #[cfg(feature = "smtp")]
///         Net(group io_free::net_group),
///         Exec(ProcessExec),
///     }
/// }
/// ```
#[macro_export]
macro_rules! vocab {
    ($name:ident, $y:ident, $r:ident { $($body:tt)* }) => {
        $crate::vocab!(@munch $name, $y, $r, [], [], $($body)*);
    };
    (@munch $name:ident, $y:ident, $r:ident, [$($yd:tt)*], [$($gd:tt)*],
        $(#[$m:meta])* $v:ident(group $($g:ident)::+) $(, $($rest:tt)*)?) => {
        $crate::vocab!(@munch $name, $y, $r, [$($yd)*],
            [$($gd)* ([$(#[$m])*] $v [$($g)::+])], $($($rest)*)?);
    };
    (@munch $name:ident, $y:ident, $r:ident, [$($yd:tt)*], [$($gd:tt)*],
        $(#[$m:meta])* $v:ident($q:ty) $(, $($rest:tt)*)?) => {
        $crate::vocab!(@munch $name, $y, $r, [$($yd)* ([$(#[$m])*] $v ($q))],
            [$($gd)*], $($($rest)*)?);
    };
    (@munch $name:ident, $y:ident, $r:ident,
        [$(([$(#[$ym:meta])*] $yv:ident ($yq:ty)))*],
        [$(([$(#[$gm:meta])*] $gv:ident [$($g:ident)::+]))*], ) => {
        /// A vocabulary generated by `vocab!`.
        pub struct $name;

        /// Every request the host answers.
        #[allow(missing_docs)]
        pub enum $y {
            $($(#[$ym])* $yv(<$yq as $crate::vocab::Request>::Params),)*
            $($(#[$gm])* $gv($($g)::+!(@yield)),)*
        }

        /// Every output the host replies with.
        #[allow(missing_docs)]
        pub enum $r<'a> {
            $($(#[$ym])* $yv(<$yq as $crate::vocab::Request>::Output<'a>),)*
            $($(#[$gm])* $gv($($g)::+!(@output 'a)),)*
            #[doc(hidden)]
            __Never(::core::convert::Infallible, ::core::marker::PhantomData<&'a ()>),
        }

        impl $crate::vocab::Vocab for $name {
            type Yield = $y;
            type Output<'a> = $r<'a>;

            fn unread_handles(ask: &$y) -> &[$crate::net::Handle] {
                ask.unread_handles()
            }

            fn refuse(ask: &$y) -> ::core::option::Option<$r<'static>> {
                ask.refuse()
            }
        }

        impl $y {
            /// The handles whose unread bytes answer this request at once,
            /// its `Request::unread_handles`, looked at by the pump before
            /// handing it to the host.
            #[allow(unused_variables)]
            pub fn unread_handles(&self) -> &[$crate::net::Handle] {
                match *self {
                    $(
                        $(#[$ym])*
                        $y::$yv(ref ask) => {
                            <$yq as $crate::vocab::Request>::unread_handles(ask)
                        }
                    )*
                    $(
                        $(#[$gm])*
                        $y::$gv(ref ask) => ask.unread_handles(),
                    )*
                }
            }

            /// The reply refusing this request on a stream out of step, its
            /// `Request::refuse`, `None` for a request touching no stream.
            #[allow(unused_variables)]
            pub fn refuse(&self) -> ::core::option::Option<$r<'static>> {
                match *self {
                    $(
                        $(#[$ym])*
                        $y::$yv(_) => {
                            <$yq as $crate::vocab::Request>::refuse().map($r::$yv)
                        }
                    )*
                    $(
                        $(#[$gm])*
                        $y::$gv(ref ask) => ask.refuse().map($r::$gv),
                    )*
                }
            }
        }

        $(
            $(#[$ym])*
            impl $crate::vocab::Yields<$yq> for $name {
                fn wrap(
                    ask: <$yq as $crate::vocab::Request>::Params,
                ) -> <$name as $crate::vocab::Vocab>::Yield {
                    $y::$yv(ask)
                }

                #[allow(unreachable_patterns)]
                fn unwrap<'a>(
                    reply: <$name as $crate::vocab::Vocab>::Output<'a>,
                ) -> Option<<$yq as $crate::vocab::Request>::Output<'a>> {
                    match reply {
                        $r::$yv(reply) => Some(reply),
                        _ => None,
                    }
                }

                fn reply<'a>(
                    reply: <$yq as $crate::vocab::Request>::Output<'a>,
                ) -> <$name as $crate::vocab::Vocab>::Output<'a> {
                    $r::$yv(reply)
                }

                #[allow(unreachable_patterns)]
                fn take(
                    ask: <$name as $crate::vocab::Vocab>::Yield,
                ) -> ::core::result::Result<
                    <$yq as $crate::vocab::Request>::Params,
                    <$name as $crate::vocab::Vocab>::Yield,
                > {
                    match ask {
                        $y::$yv(ask) => ::core::result::Result::Ok(ask),
                        ask => ::core::result::Result::Err(ask),
                    }
                }
            }
        )*

        $(
            $($g)::+!(@embed [$(#[$gm])*] $name, $y, $r, $gv);
        )*

        $crate::vocab!(@forward $name, $y,
            [$(([$(#[$ym])*] $yv ($yq)))*], [$(([$(#[$gm])*] $gv))*]);
    };
    (@forward $name:ident, $y:ident, [$(([$(#[$ym:meta])*] $yv:ident ($yq:ty)))*], []) => {
        const _: () = {
            #[allow(dead_code)]
            mod __fallback {
                $(
                    #[allow(non_snake_case)]
                    pub mod $yv {
                        pub trait Bound {}
                        impl<V> Bound for V {}
                        pub trait Answers {}
                        impl<W> Answers for W {}
                    }
                )*
            }

            #[allow(unused_imports)]
            use __fallback::*;

            $(
                /// The bounds of this entry, gated with it.
                ///
                /// A `where` predicate takes no `#[cfg]`; the `__fallback`
                /// module of the same name stands in when it is gated out.
                $(#[$ym])*
                #[allow(non_snake_case)]
                mod $yv {
                    #[allow(unused_imports)]
                    use super::*;

                    pub type Q = $yq;

                    pub trait Bound: $crate::forward::Forwards<Q> {}
                    impl<V: $crate::forward::Forwards<Q>> Bound for V {}

                    pub trait Answers: $crate::vocab::Yields<Q> {}
                    impl<W: $crate::vocab::Yields<Q>> Answers for W {}
                }
            )*

            #[allow(private_bounds, unused_doc_comments)]
            impl $y {
                /// Asks this request one level down, the reply to `answer`.
                ///
                /// For the requests a layer leaves alone. Callable when they
                /// all implement [`Forward`](crate::forward::Forward) and both
                /// `V` and `W`, the vocabulary of `answer`, yield them all: a
                /// group's sum forwards from any vocabulary embedding it.
                /// Errors from below go up as they are.
                pub async fn forward<V, W, B>(
                    self,
                    io: $crate::io::Io<V>,
                    answer: $crate::pump::Answer<'_, W, B>,
                )
                where
                    B: $crate::buffer::HostBuffers,
                    $(V: $yv::Bound,)*
                    $(W: $yv::Answers,)*
                {
                    let _ = io;

                    match self {
                        $(
                            $(#[$ym])*
                            $y::$yv(ask) => {
                                <V as $crate::forward::Forwards<$yv::Q>>::forward(io, ask, answer)
                                    .await
                            }
                        )*
                    }
                }
            }

            #[allow(private_bounds)]
            impl<V> $crate::forward::Relay<V> for $name
            where
                V: $crate::vocab::Vocab,
                $(V: $yv::Bound,)*
            {
                fn forward<B: $crate::buffer::HostBuffers>(
                    ask: $y,
                    io: $crate::io::Io<V>,
                    answer: $crate::pump::Answer<'_, $name, B>,
                ) -> impl ::core::future::Future<Output = ()> {
                    ask.forward(io, answer)
                }
            }
        };
    };
    (@forward $($rest:tt)*) => {};
    (@embed $group:ty, [$($q:ty),* $(,)?], $attrs:tt $name:ident, $y:ident, $r:ident, $v:ident) => {
        $(
            $crate::vocab!(@embed_one $group, $q, $attrs $name, $y, $r, $v);
        )*
    };
    (@embed_one $group:ty, $q:ty, [$(#[$m:meta])*] $name:ident, $y:ident, $r:ident, $v:ident) => {
        $(#[$m])*
        impl $crate::vocab::Yields<$q> for $name {
            fn wrap(
                ask: <$q as $crate::vocab::Request>::Params,
            ) -> <$name as $crate::vocab::Vocab>::Yield {
                $y::$v(<$group as $crate::vocab::Yields<$q>>::wrap(ask))
            }

            #[allow(unreachable_patterns)]
            fn unwrap<'a>(
                reply: <$name as $crate::vocab::Vocab>::Output<'a>,
            ) -> Option<<$q as $crate::vocab::Request>::Output<'a>> {
                match reply {
                    $r::$v(reply) => <$group as $crate::vocab::Yields<$q>>::unwrap(reply),
                    _ => None,
                }
            }

            fn reply<'a>(
                reply: <$q as $crate::vocab::Request>::Output<'a>,
            ) -> <$name as $crate::vocab::Vocab>::Output<'a> {
                $r::$v(<$group as $crate::vocab::Yields<$q>>::reply(reply))
            }

            #[allow(unreachable_patterns)]
            fn take(
                ask: <$name as $crate::vocab::Vocab>::Yield,
            ) -> ::core::result::Result<
                <$q as $crate::vocab::Request>::Params,
                <$name as $crate::vocab::Vocab>::Yield,
            > {
                match ask {
                    $y::$v(ask) => <$group as $crate::vocab::Yields<$q>>::take(ask).map_err($y::$v),
                    ask => ::core::result::Result::Err(ask),
                }
            }
        }
    };
}

/// Declares a capability trait whose bounds only hold under its `#[cfg]`.
///
/// With the cfg on, every type meeting the bounds has it; off, every type
/// does. A coroutine whose requests depend on cargo features bounds its
/// vocabulary by such traits, a `#[cfg]` on a `where` predicate being unstable.
///
/// ```rust,ignore
/// capability! {
///     #[cfg(feature = "smtp")]
///     trait SendIo: NetIo + Yields<ProcessExec>
/// }
/// ```
#[macro_export]
macro_rules! capability {
    ($(#[doc = $doc:expr])* #[cfg($c:meta)] $vis:vis trait $name:ident: $($bound:tt)+) => {
        $(#[doc = $doc])*
        #[cfg($c)]
        $vis trait $name: $($bound)+ {}

        #[cfg($c)]
        impl<V: $($bound)+> $name for V {}

        $(#[doc = $doc])*
        #[cfg(not($c))]
        $vis trait $name {}

        #[cfg(not($c))]
        impl<V> $name for V {}
    };
}
