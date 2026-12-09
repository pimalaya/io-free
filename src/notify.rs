//! # Notification requests
//!
//! Desktop notifications shown by the host, so coroutines talk to no
//! notification service of their own.

use core::{error::Error, fmt};

use alloc::{string::String, sync::Arc};

use crate::{
    driver::Yielding,
    io::{AsIs, Io},
    vocab::{Request, Vocab, Yields},
};

/// Why a notification could not be shown: the coroutine goes on.
#[derive(Clone, Debug)]
pub enum NotifySendError {
    /// No notification service answered the host.
    Unavailable,
    /// The host's own error, whole: it is this error's source.
    Failed(Arc<dyn Error + Send + Sync>),
}

impl NotifySendError {
    /// Wraps the host's own error, keeping its source chain.
    pub fn failed(err: impl Error + Send + Sync + 'static) -> Self {
        Self::Failed(Arc::new(err))
    }
}

impl fmt::Display for NotifySendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable => f.write_str("No notification service on the host"),
            Self::Failed(_) => f.write_str("Notification request failed"),
        }
    }
}

impl Error for NotifySendError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Unavailable => None,
            Self::Failed(err) => Some(&**err),
        }
    }
}

/// What [`NotifySend`] asks.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct NotifySendParams {
    /// The one-line summary, the notification's title.
    pub summary: String,
    /// The text under it.
    pub body: String,
    /// The sound played with it, a name of the freedesktop sound naming
    /// specification such as `alarm-clock-elapsed` (the `sound-name`
    /// hint); `None` for the service's own choice.
    pub sound_name: Option<String>,
}

/// Shows one desktop notification.
pub enum NotifySend {}

impl Request for NotifySend {
    type Params = NotifySendParams;
    type Output<'a> = Result<(), NotifySendError>;
}

/// The notification request asked through [`Io`].
impl<V: Vocab> Io<V> {
    /// Shows the notification `params` describe.
    pub fn notify_send(
        self,
        params: NotifySendParams,
    ) -> Yielding<V, NotifySend, AsIs<Result<(), NotifySendError>>>
    where
        V: Yields<NotifySend>,
    {
        Yielding::new(params, |reply| reply)
    }
}

crate::slot::route!(Notify: NotifySend);
