//! Web service foundation: protocol-neutral core for the web module family.
//!
//! The crate provides two foundations today:
//!
//! - The **layered error model**: [`error::Error`] is a single enum with one
//!   variant per layer, ordered from caller-facing to internal (`Validation`,
//!   `Auth`, `Business`, `RemoteResource`, `Resource`, `Service`, `System`).
//!   `System`, `Service`, `Resource`, and
//!   `RemoteResource` wrap arbitrary underlying errors; `Validation` uses its
//!   own field-issue rules; `Auth` and `Business` accept upper-layer error
//!   types through [`error::AuthError`] and [`error::BusinessError`]. Call
//!   sites pick the layer with the layer macros (`system!`, `service!`,
//!   `resource!`, `remote_resource!`, `auth!`, `business!`) or their `bail_*!`
//!   early-return counterparts (`return Err(Error::layer(error))`).
//! - The **transport-neutral routing core**: [`Web`] (module name `web`) owns a
//!   registry of [`Operation`]s — stable name plus typed handler — while
//!   capability modules bind their own transport routes to operation names and
//!   dispatch through [`Operation::call`]. [`RequestContext`] carries named
//!   parameters and typed extensions, and [`Transport`] is an open identifier
//!   whose name is supplied by the delivering capability module (the base
//!   enumerates no transports).
//!
//! `Error` is the application-layer error type: the `api` layer
//! (controller / handler) always uses it, the `service` layer uses it when it
//! serves this web application, and DAO / repository or storage modules keep
//! their own error types and map them to a layer at the boundary.
//!
//! Response contracts (`code`, `message`, `error`, `data`), transport bindings,
//! lifecycle (`serve` / shutdown), and configuration arrive with later stages;
//! the public API never exposes HTTP implementation types.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod error;
mod lang;
mod macros;
mod module;
pub mod route;

#[cfg(test)]
mod test_support;

pub use error::{AuthError, BusinessError, Error, FieldIssue, ValidationError, ValidationReason};
pub use module::{Web, global, init, try_global};
pub use route::{Extensions, Operation, RequestContext, RouteError, Transport};
