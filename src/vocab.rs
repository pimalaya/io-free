//! # Requests and vocabularies
//!
//! What a coroutine asks, and the sums of requests an application's host
//! answers.

use crate::{
    buffer::{Handle, ReadView},
    pump::Refused,
};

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
    /// The default panics: only a request overriding `unread_handles` is
    /// ever woken, and it must override this too.
    fn wake<'a>(handle: Handle, view: ReadView<'a>) -> Self::Output<'a> {
        let _ = (handle, view);
        panic!("a request with unread handles must implement wake")
    }

    /// The streams the request touches: a run dropped after asking it marks
    /// them out of step, and it is refused while one of them is. None by
    /// default.
    fn handles(ask: &Self::Params) -> &[Handle] {
        let _ = ask;
        &[]
    }

    /// The stream the request closes, `None` by default: never refused, and
    /// no longer the run's to mark once asked.
    fn closes(ask: &Self::Params) -> Option<Handle> {
        let _ = ask;
        None
    }

    /// The reply refusing the request for `why`, unseen by the host, for a
    /// request with [`Self::handles`]; `None`, the default, for any other.
    ///
    /// A pump answers it so when one of its streams is out of step, a reply
    /// of the run dropped before may still be on the stream, or when its run
    /// tracks too many streams.
    fn refuse<'a>(why: Refused) -> Option<Self::Output<'a>> {
        let _ = why;
        None
    }
}

/// A request whose reply may be a failure built from its error alone.
///
/// [`Answer::fail`](crate::pump::Answer::fail) answers it so, whatever the
/// request's domain.
pub trait Fallible: Request {
    /// The error the request fails with.
    type Error;

    /// The reply failing the request with `err`.
    fn fail<'a>(err: Self::Error) -> Self::Output<'a>;
}

/// A read answered by lending a stream's unread bytes.
///
/// The pump lends the bytes the host recorded
/// ([`Answer::lend`](crate::pump::Answer::lend)), and a peek-or-read
/// ([`PeekOrRead`](crate::driver::PeekOrRead)) falls back on it when the
/// stream holds none.
pub trait Lend: Fallible {
    /// The read of `handle`'s next bytes, with no timeout of its own.
    fn ask(handle: Handle) -> Self::Params;

    /// The reply lending `view`.
    fn reply<'a>(view: ReadView<'a>) -> Self::Output<'a>;

    /// The view a reply lends, or the error it failed with.
    fn view<'a>(reply: Self::Output<'a>) -> Result<ReadView<'a>, Self::Error>;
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
    /// `vocab!` generates it, at no cost for a vocabulary whose requests all
    /// keep the default.
    fn unread_handles(ask: &Self::Yield) -> &[Handle];

    /// The streams `r#yield` touches ([`Request::handles`] of the request
    /// it holds). `vocab!` generates it.
    fn handles(ask: &Self::Yield) -> &[Handle];

    /// The stream `r#yield` closes ([`Request::closes`] of the request it
    /// holds). `vocab!` generates it.
    fn closes(ask: &Self::Yield) -> Option<Handle>;

    /// The reply refusing `r#yield` for `why`, unseen by the host
    /// ([`Request::refuse`] of the request it holds). `vocab!` generates it.
    fn refuse(ask: &Self::Yield, why: Refused) -> Option<Self::Output<'static>>;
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

/// A request is the vocabulary of itself alone: a module serving one
/// request names it as its vocabulary.
impl<Q: Request> Vocab for Q {
    type Yield = Q::Params;
    type Output<'a> = Q::Output<'a>;

    fn unread_handles(ask: &Q::Params) -> &[Handle] {
        Q::unread_handles(ask)
    }

    fn handles(ask: &Q::Params) -> &[Handle] {
        Q::handles(ask)
    }

    fn closes(ask: &Q::Params) -> Option<Handle> {
        Q::closes(ask)
    }

    fn refuse(_: &Q::Params, why: Refused) -> Option<Q::Output<'static>> {
        Q::refuse(why)
    }
}

/// A request yields itself.
impl<Q: Request> Yields<Q> for Q {
    fn wrap(ask: Q::Params) -> Q::Params {
        ask
    }

    fn unwrap<'a>(reply: Q::Output<'a>) -> Option<Q::Output<'a>> {
        Some(reply)
    }

    fn reply<'a>(reply: Q::Output<'a>) -> Q::Output<'a> {
        reply
    }

    fn take(ask: Q::Params) -> Result<Q::Params, Q::Params> {
        Ok(ask)
    }
}

/// Generates an application's vocabulary and its yield and output sums.
///
/// An entry, `#[cfg]` allowed, is a request or `Name(group path)`, a group in
/// one variant (io-net's `net_group!`, say). Without groups, the sum gets a
/// `forward` method and the vocabulary [`Relay`].
///
/// A group is a macro of any crate answering three calls: `(@yield)`, its
/// request sum; `(@output 'a)`, its reply sum; `(@embed $io, ...)`, where
/// `$io` is this crate's path, so that it calls `$io::vocab!(@embed ...)`
/// with its vocabulary, its requests and the tokens it was given.
///
/// [`Relay`]: crate::forward::Relay
///
/// ```rust,ignore
/// vocab! {
///     App, AppYield, AppOutput {
///         #[cfg(feature = "smtp")]
///         Net(group io_net::net_group),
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

            fn unread_handles(ask: &$y) -> &[$crate::buffer::Handle] {
                ask.unread_handles()
            }

            fn handles(ask: &$y) -> &[$crate::buffer::Handle] {
                ask.handles()
            }

            fn closes(ask: &$y) -> ::core::option::Option<$crate::buffer::Handle> {
                ask.closes()
            }

            fn refuse(
                ask: &$y,
                why: $crate::pump::Refused,
            ) -> ::core::option::Option<$r<'static>> {
                ask.refuse(why)
            }
        }

        impl $y {
            /// The handles whose unread bytes answer this request at once,
            /// its `Request::unread_handles`.
            #[allow(unused_variables)]
            pub fn unread_handles(&self) -> &[$crate::buffer::Handle] {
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

            /// The streams this request touches, its `Request::handles`.
            #[allow(unused_variables)]
            pub fn handles(&self) -> &[$crate::buffer::Handle] {
                match *self {
                    $(
                        $(#[$ym])*
                        $y::$yv(ref ask) => <$yq as $crate::vocab::Request>::handles(ask),
                    )*
                    $(
                        $(#[$gm])*
                        $y::$gv(ref ask) => ask.handles(),
                    )*
                }
            }

            /// The stream this request closes, its `Request::closes`.
            #[allow(unused_variables)]
            pub fn closes(&self) -> ::core::option::Option<$crate::buffer::Handle> {
                match *self {
                    $(
                        $(#[$ym])*
                        $y::$yv(ref ask) => <$yq as $crate::vocab::Request>::closes(ask),
                    )*
                    $(
                        $(#[$gm])*
                        $y::$gv(ref ask) => ask.closes(),
                    )*
                }
            }

            /// The reply refusing this request for `why`, its
            /// `Request::refuse`, `None` for a request touching no stream.
            #[allow(unused_variables)]
            pub fn refuse(
                &self,
                why: $crate::pump::Refused,
            ) -> ::core::option::Option<$r<'static>> {
                match *self {
                    $(
                        $(#[$ym])*
                        $y::$yv(_) => {
                            <$yq as $crate::vocab::Request>::refuse(why).map($r::$yv)
                        }
                    )*
                    $(
                        $(#[$gm])*
                        $y::$gv(ref ask) => ask.refuse(why).map($r::$gv),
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
            $($g)::+!(@embed $crate, [$(#[$gm])*] $name, $y, $r, $gv);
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
                /// Callable when every entry is a
                /// [`Forward`](crate::forward::Forward) both `V` and `W`
                /// (the vocabulary of `answer`) yield. Errors go up as is.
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

#[cfg(test)]
mod tests {
    use alloc::string::String;

    use crate::{
        buffer::Handle,
        vocab::{Request, Yields},
    };

    /// Opens a stream.
    pub enum Connect {}

    impl Request for Connect {
        type Params = String;
        type Output<'a> = ();
    }

    /// Reads a stream.
    pub enum Read {}

    impl Request for Read {
        type Params = Handle;
        type Output<'a> = ();
    }

    /// Closes a stream.
    pub enum Close {}

    impl Request for Close {
        type Params = Handle;
        type Output<'a> = ();
    }

    /// Reads an environment variable.
    pub enum EnvGet {}

    impl Request for EnvGet {
        type Params = String;
        type Output<'a> = Option<String>;
    }

    vocab! {
        Stream, StreamYield, StreamOutput {
            Connect(Connect),
            Read(Read),
            Close(Close),
        }
    }

    /// The stream group, embedded as `Stream(group ...)`.
    macro_rules! stream_group {
        (@yield) => { crate::vocab::tests::StreamYield };
        (@output $a:lifetime) => { crate::vocab::tests::StreamOutput<$a> };
        (@embed $io:tt, $($args:tt)*) => {
            $io::vocab!(@embed crate::vocab::tests::Stream, [
                crate::vocab::tests::Connect,
                crate::vocab::tests::Read,
                crate::vocab::tests::Close,
            ], $($args)*);
        };
    }

    use stream_group;

    vocab! {
        Grouped, GroupedYield, GroupedOutput {
            Stream(group crate::vocab::tests::stream_group),
            Env(EnvGet),
        }
    }

    vocab! {
        Gated, GatedYield, GatedOutput {
            Read(Read),
            #[cfg(any())]
            Close(Close),
            #[cfg(all())]
            Connect(Connect),
        }
    }

    /// `take` picks a request out of the sum, through a group's variant
    /// too, and gives the sum back whole for any other request; a gated-in
    /// entry has it, a gated-out one has none to call.
    #[test]
    fn take_picks_plain_grouped_and_gated_entries() {
        let env = <Grouped as Yields<EnvGet>>::wrap(String::from("HOME"));
        let env = <Grouped as Yields<Close>>::take(env).expect_err("an env");
        assert!(<Grouped as Yields<EnvGet>>::take(env).is_ok());

        let close = <Grouped as Yields<Close>>::wrap(Handle(4));
        let close = <Grouped as Yields<Read>>::take(close).expect_err("a close");
        let close = <Grouped as Yields<EnvGet>>::take(close).expect_err("a close");
        assert_eq!(
            <Grouped as Yields<Close>>::take(close).ok(),
            Some(Handle(4))
        );

        let connect = <Gated as Yields<Connect>>::wrap(String::from("x"));
        let connect = <Gated as Yields<Read>>::take(connect).expect_err("a connect");
        assert_eq!(
            <Gated as Yields<Connect>>::take(connect).ok(),
            Some(String::from("x"))
        );
    }
}
