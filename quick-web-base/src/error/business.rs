//! Business error contract for upper layers.

/// Error type supplied by an upper layer for the `Business` layer.
///
/// Only error types that explicitly implement this trait are accepted by
/// [`Error::business`](crate::Error::business) and
/// [`business!`](crate::business), so arbitrary errors cannot be placed in the
/// `Business` layer.
///
/// ```
/// use quick_web_base::{BusinessError, Error};
///
/// #[derive(Debug)]
/// struct OrderClosed;
///
/// impl std::fmt::Display for OrderClosed {
///     fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
///         formatter.write_str("order is closed")
///     }
/// }
///
/// impl std::error::Error for OrderClosed {}
/// impl BusinessError for OrderClosed {}
///
/// let error = Error::business(OrderClosed);
/// assert_eq!(error.layer(), "business");
/// ```
///
/// An arbitrary error type is rejected at compile time:
///
/// ```compile_fail
/// use quick_web_base::Error;
///
/// let _ = Error::business(std::io::Error::other("closed"));
/// ```
pub trait BusinessError: std::error::Error + Send + Sync + 'static {}
