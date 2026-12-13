//! # Slots
//!
//! The places of an application's catalogue ([`app!`](crate::app!)). Each
//! request names the slot serving it ([`Route`]), fixed by the crate
//! defining the request (io-net routes its own to `NetSlot`); a module fills
//! one slot, and an application holds one module per slot.
//!
//! A request served alone may be its own slot (`type Slot = Self`), sparing
//! a marker.

use crate::vocab::Request;

/// The slot serving a request.
pub trait Route: Request {
    /// The slot, a marker type.
    type Slot: 'static;
}
