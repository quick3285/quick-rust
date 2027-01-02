//! Transport-neutral routing core.
//!
//! Routing in `quick-web-base` is an **operation registry**, not a URL router:
//! [`Operation`] pairs a stable name with a typed handler, and
//! [`Web`](crate::Web) stores operations under that name. Capability modules
//! own the transport-specific bindings and dispatch received requests by
//! looking up the operation and calling [`Operation::call`].
//!
//! [`RequestContext`] carries the transport-neutral inputs besides the primary
//! payload (named parameters and typed extensions); [`Transport`] is an open
//! identifier whose name is supplied by the capability module that delivered
//! the request — the base does not enumerate transports.

mod context;
mod error;
mod operation;
#[cfg(test)]
mod test;

pub use context::{Extensions, RequestContext, Transport};
pub use error::RouteError;
pub use operation::Operation;
