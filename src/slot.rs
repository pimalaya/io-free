//! # Slots
//!
//! The places of an application's catalogue ([`app!`](crate::app!)). Each
//! request names the slot serving it ([`Route`]), fixed by the crate
//! defining the request; a module fills one slot, and an application holds
//! one module per slot.
//!
//! A request served alone may be its own slot (`type Slot = Self`), sparing
//! a marker.

use crate::vocab::Request;

/// The slot serving a request.
pub trait Route: Request {
    /// The slot, a marker type.
    type Slot: 'static;
}

/// The network: the [`Net`](crate::net::Net) group, streams and datagram
/// sockets in one handle table.
pub enum Net {}

/// Files, directories and paths.
pub enum Fs {}

/// Programs.
pub enum Process {}

/// The clock.
pub enum Time {}

/// The secure source of randomness.
pub enum Random {}

/// Environment variables.
pub enum Env {}

/// Desktop notifications.
pub enum Notify {}

/// Routes the requests of a file to their slot, beside their definitions.
macro_rules! route {
    ($slot:ident: $($q:ty),+ $(,)?) => {
        $(
            impl $crate::slot::Route for $q {
                type Slot = $crate::slot::$slot;
            }
        )+
    };
}

pub(crate) use route;
