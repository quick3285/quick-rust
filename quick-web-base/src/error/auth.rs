//! Authentication / authorization error contract for upper layers.

/// Error type supplied by an upper layer for the `Auth` layer.
///
/// Only error types that explicitly implement this trait are accepted by
/// [`Error::auth`](crate::Error::auth) and [`auth!`](crate::auth), so
/// arbitrary errors cannot be placed in the `Auth` layer.
///
/// ```
/// use quick_web_base::{AuthError, Error};
///
/// #[derive(Debug)]
/// struct TokenExpired;
///
/// impl std::fmt::Display for TokenExpired {
///     fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
///         formatter.write_str("token expired")
///     }
/// }
///
/// impl std::error::Error for TokenExpired {}
/// impl AuthError for TokenExpired {}
///
/// let error = Error::auth(TokenExpired);
/// assert_eq!(error.layer(), "auth");
/// ```
///
/// An arbitrary error type is rejected at compile time:
///
/// ```compile_fail
/// use quick_web_base::Error;
///
/// let _ = Error::auth(std::io::Error::other("denied"));
/// ```
pub trait AuthError: std::error::Error + Send + Sync + 'static {}
