//! Layered error model for the web stack.
//!
//! [`Error`] is a single enum with one variant per layer, ordered from the
//! most caller-facing layer down to the most internal: `Validation`, `Auth`,
//! `Business`, `RemoteResource`, `Resource`, `Service`, and `System`.
//!
//! - `System`, `Service`, `Resource`, and `RemoteResource` wrap an arbitrary
//!   underlying error, preserving it as `std::error::Error::source`.
//! - `Validation` carries [`ValidationError`]: collected field issues with
//!   their own rules and messages.
//! - `Auth` and `Business` carry error types declared by upper layers through
//!   [`AuthError`] and [`BusinessError`].
//!
//! This crate models only the error itself. Numeric codes, caller-facing
//! messages, masking, and the `{ code, message, error, data }` payload belong
//! to the response contract (`WebResponseApi`) implemented by capability
//! modules.
//!
//! `Error` is the application-layer error type: the `api` layer
//! (controller / handler) always uses it; the `service` layer uses it when it
//! serves this web application, while DAO / repository and storage modules
//! keep their own error types and map them to a layer at the boundary.
//!
//! Because this crate cannot know downstream error types, and Rust's orphan
//! rules prevent an application from adding `From<DownstreamError>` for
//! [`Error`], call sites choose the layer explicitly with the layer macros
//! (`system!`, `service!`, `resource!`, `remote_resource!`, `auth!`,
//! `business!`) or the matching constructors. The macros accept the trailing
//! `?` either inside or outside the macro.

mod auth;
mod business;
#[cfg(test)]
mod test;
pub mod validation;

use std::fmt;

pub use auth::AuthError;
pub use business::BusinessError;
pub use validation::{FieldIssue, ValidationError, ValidationReason};

/// Error model of the web stack: one enum, one variant per layer.
///
/// | Variant | Layer | Payload |
/// | --- | --- | --- |
/// | [`Error::Validation`] | Invalid request input | [`ValidationError`] |
/// | [`Error::Auth`] | Identity and permission problems | upper-layer [`AuthError`] type |
/// | [`Error::Business`] | Business rule or resource state rejections | upper-layer [`BusinessError`] type |
/// | [`Error::RemoteResource`] | Remote calls: HTTP/RPC, databases, caches, queues, object storage | any `Error + Send + Sync + 'static` |
/// | [`Error::Resource`] | Local resources: files, local sockets, processes, configuration | any `Error + Send + Sync + 'static` |
/// | [`Error::Service`] | Fixed routing / ingress rejections (reserved for the framework) | any `Error + Send + Sync + 'static` |
/// | [`Error::System`] | Defects, broken invariants, invalid configuration, lifecycle failures | any `Error + Send + Sync + 'static` |
#[derive(Debug)]
pub enum Error {
    /// Request input is invalid; carries the collected field issues.
    Validation(ValidationError),
    /// Identity or permission problem; the error type is supplied by an
    /// upper layer implementing [`AuthError`].
    Auth(Box<dyn AuthError>),
    /// Business rule or resource state does not allow the operation; the
    /// error type is supplied by an upper layer implementing
    /// [`BusinessError`].
    Business(Box<dyn BusinessError>),
    /// Failure to use a remote resource such as an HTTP/RPC endpoint,
    /// database, cache, or queue.
    RemoteResource(Box<dyn std::error::Error + Send + Sync + 'static>),
    /// Failure to use a local resource such as a file, process, or local
    /// socket.
    Resource(Box<dyn std::error::Error + Send + Sync + 'static>),
    /// Fixed rejections produced at the routing / ingress layer; reserved for
    /// the framework.
    Service(Box<dyn std::error::Error + Send + Sync + 'static>),
    /// Program defects, broken invariants, invalid configuration, or
    /// lifecycle failures.
    System(Box<dyn std::error::Error + Send + Sync + 'static>),
}

impl Error {
    /// Wraps an arbitrary underlying error in the `System` layer.
    pub fn system<E>(error: E) -> Self
    where
        E: std::error::Error + Send + Sync + 'static,
    {
        Self::System(Box::new(error))
    }

    /// Wraps an arbitrary underlying error in the `Service` layer.
    pub fn service<E>(error: E) -> Self
    where
        E: std::error::Error + Send + Sync + 'static,
    {
        Self::Service(Box::new(error))
    }

    /// Wraps an arbitrary underlying error in the `Resource` layer.
    pub fn resource<E>(error: E) -> Self
    where
        E: std::error::Error + Send + Sync + 'static,
    {
        Self::Resource(Box::new(error))
    }

    /// Wraps an arbitrary underlying error in the `RemoteResource` layer.
    pub fn remote_resource<E>(error: E) -> Self
    where
        E: std::error::Error + Send + Sync + 'static,
    {
        Self::RemoteResource(Box::new(error))
    }

    /// Creates a `Validation` error from a [`ValidationError`], a summary
    /// message (`String` / `&str`), or any type convertible into
    /// [`ValidationError`].
    pub fn validation(error: impl Into<ValidationError>) -> Self {
        Self::Validation(error.into())
    }

    /// Wraps an upper-layer error type in the `Auth` layer.
    pub fn auth<E: AuthError>(error: E) -> Self {
        Self::Auth(Box::new(error))
    }

    /// Wraps an upper-layer error type in the `Business` layer.
    pub fn business<E: BusinessError>(error: E) -> Self {
        Self::Business(Box::new(error))
    }

    /// Stable lowercase layer name: `system`, `service`, `resource`,
    /// `remote_resource`, `validation`, `auth`, or `business`.
    pub fn layer(&self) -> &'static str {
        match self {
            Self::Validation(_) => "validation",
            Self::Auth(_) => "auth",
            Self::Business(_) => "business",
            Self::RemoteResource(_) => "remote_resource",
            Self::Resource(_) => "resource",
            Self::Service(_) => "service",
            Self::System(_) => "system",
        }
    }

    /// Whether this layer is a server-side fault (`System`, `Resource`,
    /// `RemoteResource`).
    pub fn is_server_fault(&self) -> bool {
        matches!(
            self,
            Self::System(_) | Self::Resource(_) | Self::RemoteResource(_)
        )
    }

    /// Validation issues; empty for every other layer.
    pub fn issues(&self) -> &[FieldIssue] {
        match self {
            Self::Validation(error) => error.issues(),
            _ => &[],
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Validation(error) => write!(formatter, "validation error: {error}"),
            Self::Auth(error) => write!(formatter, "auth error: {error}"),
            Self::Business(error) => write!(formatter, "business error: {error}"),
            Self::RemoteResource(error) => write!(formatter, "remote resource error: {error}"),
            Self::Resource(error) => write!(formatter, "resource error: {error}"),
            Self::Service(error) => write!(formatter, "service error: {error}"),
            Self::System(error) => write!(formatter, "system error: {error}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Auth(error) => Some(error.as_ref()),
            Self::Business(error) => Some(error.as_ref()),
            Self::RemoteResource(error)
            | Self::Resource(error)
            | Self::Service(error)
            | Self::System(error) => Some(error.as_ref()),
            Self::Validation(_) => None,
        }
    }
}

impl From<ValidationError> for Error {
    fn from(error: ValidationError) -> Self {
        Self::Validation(error)
    }
}
