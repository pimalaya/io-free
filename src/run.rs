//! # Runners
//!
//! What runs coroutines to completion over a catalogue: [`Run`] blocking,
//! [`RunAsync`] as a future. The `App` of [`app!`](crate::app!) and
//! [`app_async!`](crate::app_async!) implements one of them, and so does
//! its `AppWithBuffers`, the modules over read buffers a session keeps.
//!
//! A protocol library extends both with its commands through
//! [`run_traits!`](crate::run_traits!), instead of shipping a client: each
//! command is one `run` of its coroutine on whatever runner the application
//! built.

use core::{
    future::Future,
    pin::{Pin, pin},
};

use crate::{io::Io, vocab::Vocab};

/// Runs coroutines to completion over a catalogue, blocking.
pub trait Run {
    /// The catalogue's vocabulary.
    type Vocab: Vocab;

    /// Pumps `coroutine` to completion: one loop per output type.
    fn pump<T>(&mut self, coroutine: Pin<&mut (dyn Future<Output = T> + '_)>) -> T;

    /// Builds the coroutine from an [`Io`], pumps it, returns its output.
    fn run<F, Fut>(&mut self, f: F) -> Fut::Output
    where
        F: FnOnce(Io<Self::Vocab>) -> Fut,
        Fut: Future,
    {
        let coroutine = pin!(f(Io::new()));
        self.pump(coroutine)
    }
}

/// Runs coroutines to completion over a catalogue, as a future.
///
/// The future is spelled `impl Future + Send`, not an `async fn`: a
/// library's generic extension trait calling `run` would lose its `Send`.
/// `f` is called before the future is built, so it needs no `Send`.
pub trait RunAsync {
    /// The catalogue's vocabulary.
    type Vocab: Vocab;

    /// Builds the coroutine from an [`Io`], pumps it, resolves to its
    /// output.
    fn run<F, Fut>(&mut self, f: F) -> impl Future<Output = Fut::Output> + Send
    where
        F: FnOnce(Io<Self::Vocab>) -> Fut,
        Fut: Future + Send;
}

/// Generates a library's two extension traits over [`Run`] and
/// [`RunAsync`], from one list of commands.
///
/// Each trait has a blanket implementation for every runner whose
/// vocabulary has the capability trait after `vocab:`, and one method per
/// command, running the command's expression built from the `Io` named
/// between bars. A command moves its arguments into its coroutine.
///
/// ```rust,ignore
/// use io_free::run_traits;
///
/// run_traits! {
///     /// The IMAP commands, run blocking.
///     pub trait ImapRun;
///     /// The IMAP commands, run as futures.
///     pub trait ImapRunAsync;
///     vocab: ImapIo;
///     |io|
///
///     /// `NOOP`.
///     fn imap_noop(handle: Handle) -> Result<ImapNoopOutput, ImapSendError> {
///         imap_noop(io, handle)
///     }
/// }
/// ```
#[macro_export]
macro_rules! run_traits {
    (
        $(#[$sm:meta])*
        $sv:vis trait $sync:ident;
        $(#[$am:meta])*
        $av:vis trait $async:ident;
        vocab: $($bound:ident)::+;
        |$io:ident|
        $(
            $(#[$m:meta])*
            fn $name:ident($($arg:ident: $ty:ty),* $(,)?) -> $out:ty {
                $body:expr
            }
        )*
    ) => {
        $(#[$sm])*
        $sv trait $sync: $crate::run::Run<Vocab: $($bound)::+> {
            $(
                $(#[$m])*
                fn $name(&mut self, $($arg: $ty),*) -> $out {
                    $crate::run::Run::run(self, move |$io| $body)
                }
            )*
        }

        impl<R: $crate::run::Run<Vocab: $($bound)::+>> $sync for R {}

        $(#[$am])*
        $av trait $async: $crate::run::RunAsync<Vocab: $($bound)::+> {
            $(
                $(#[$m])*
                fn $name(
                    &mut self,
                    $($arg: $ty),*
                ) -> impl ::core::future::Future<Output = $out> + ::core::marker::Send {
                    $crate::run::RunAsync::run(self, move |$io| $body)
                }
            )*
        }

        impl<R: $crate::run::RunAsync<Vocab: $($bound)::+>> $async for R {}
    };
}
