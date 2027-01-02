//! Call-site layer macros (`system!`, `service!`, `resource!`,
//! `remote_resource!`, `auth!`, `business!`) and early-return macros
//! (`bail_system!`, `bail_service!`, `bail_resource!`,
//! `bail_remote_resource!`, `bail_validation!`, `bail_auth!`,
//! `bail_business!`).
//!
//! The layer macros rewrite a fallible expression's error into the named layer
//! with the layer constructor. The trailing `?` may be written either inside
//! or outside the macro:
//!
//! - `system!(expr?)` expands to `(expr).map_err(Error::system)?` and
//!   evaluates to the success value `T`.
//! - `system!(expr)?` is equivalent to the above.
//! - `system!(expr)` expands to `(expr).map_err(Error::system)` and yields
//!   `Result<T, Error>`.
//!
//! The bail macros are the early-return shorthand: `bail_business!(error)`
//! expands to `return Err(Error::business(error))`. They take an error
//! value (not a `Result`) and return from the enclosing function, which must
//! return `Error` or a type convertible from it.

/// Wraps a fallible expression in the `System` layer.
///
/// The trailing `?` may be written inside or outside the macro.
///
/// ```
/// use quick_web_base::{Error, system};
///
/// fn load() -> Result<u32, std::io::Error> {
///     Ok(1)
/// }
///
/// fn run() -> Result<u32, Error> {
///     let a = system!(load()?);
///     let b = system!(load())?;
///     Ok(a + b)
/// }
///
/// assert_eq!(run().unwrap(), 2);
/// ```
#[macro_export]
macro_rules! system {
    (@munch [$($acc:tt)*] ?) => {
        ($($acc)*).map_err($crate::Error::system)?
    };
    (@munch [$($acc:tt)*]) => {
        ($($acc)*).map_err($crate::Error::system)
    };
    (@munch [$($acc:tt)*] $t:tt $($rest:tt)*) => {
        $crate::system!(@munch [$($acc)* $t] $($rest)*)
    };
    ($($t:tt)+) => {
        $crate::system!(@munch [] $($t)+)
    };
}

/// Wraps a fallible expression in the `Service` layer.
///
/// The trailing `?` may be written inside or outside the macro.
#[macro_export]
macro_rules! service {
    (@munch [$($acc:tt)*] ?) => {
        ($($acc)*).map_err($crate::Error::service)?
    };
    (@munch [$($acc:tt)*]) => {
        ($($acc)*).map_err($crate::Error::service)
    };
    (@munch [$($acc:tt)*] $t:tt $($rest:tt)*) => {
        $crate::service!(@munch [$($acc)* $t] $($rest)*)
    };
    ($($t:tt)+) => {
        $crate::service!(@munch [] $($t)+)
    };
}

/// Wraps a fallible expression in the `Resource` layer.
///
/// The trailing `?` may be written inside or outside the macro.
#[macro_export]
macro_rules! resource {
    (@munch [$($acc:tt)*] ?) => {
        ($($acc)*).map_err($crate::Error::resource)?
    };
    (@munch [$($acc:tt)*]) => {
        ($($acc)*).map_err($crate::Error::resource)
    };
    (@munch [$($acc:tt)*] $t:tt $($rest:tt)*) => {
        $crate::resource!(@munch [$($acc)* $t] $($rest)*)
    };
    ($($t:tt)+) => {
        $crate::resource!(@munch [] $($t)+)
    };
}

/// Wraps a fallible expression in the `RemoteResource` layer.
///
/// The trailing `?` may be written inside or outside the macro.
#[macro_export]
macro_rules! remote_resource {
    (@munch [$($acc:tt)*] ?) => {
        ($($acc)*).map_err($crate::Error::remote_resource)?
    };
    (@munch [$($acc:tt)*]) => {
        ($($acc)*).map_err($crate::Error::remote_resource)
    };
    (@munch [$($acc:tt)*] $t:tt $($rest:tt)*) => {
        $crate::remote_resource!(@munch [$($acc)* $t] $($rest)*)
    };
    ($($t:tt)+) => {
        $crate::remote_resource!(@munch [] $($t)+)
    };
}

/// Wraps a fallible expression in the `Auth` layer.
///
/// The error type must implement [`AuthError`](crate::AuthError); the trailing
/// `?` may be written inside or outside the macro.
#[macro_export]
macro_rules! auth {
    (@munch [$($acc:tt)*] ?) => {
        ($($acc)*).map_err($crate::Error::auth)?
    };
    (@munch [$($acc:tt)*]) => {
        ($($acc)*).map_err($crate::Error::auth)
    };
    (@munch [$($acc:tt)*] $t:tt $($rest:tt)*) => {
        $crate::auth!(@munch [$($acc)* $t] $($rest)*)
    };
    ($($t:tt)+) => {
        $crate::auth!(@munch [] $($t)+)
    };
}

/// Wraps a fallible expression in the `Business` layer.
///
/// The error type must implement [`BusinessError`](crate::BusinessError); the
/// trailing `?` may be written inside or outside the macro.
///
/// ```
/// use quick_web_base::{BusinessError, Error, business};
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
/// fn close() -> Result<(), OrderClosed> {
///     Err(OrderClosed)
/// }
///
/// fn run() -> Result<(), Error> {
///     business!(close()?);
///     Ok(())
/// }
///
/// assert_eq!(run().unwrap_err().layer(), "business");
/// ```
#[macro_export]
macro_rules! business {
    (@munch [$($acc:tt)*] ?) => {
        ($($acc)*).map_err($crate::Error::business)?
    };
    (@munch [$($acc:tt)*]) => {
        ($($acc)*).map_err($crate::Error::business)
    };
    (@munch [$($acc:tt)*] $t:tt $($rest:tt)*) => {
        $crate::business!(@munch [$($acc)* $t] $($rest)*)
    };
    ($($t:tt)+) => {
        $crate::business!(@munch [] $($t)+)
    };
}

/// Builds a `System`-layer error and returns it early from the current
/// function.
///
/// Expands to `return Err(Error::system(error))`; the enclosing function
/// must return [`Error`](crate::Error) (or a type convertible from it)
/// and the error value is any `Error + Send + Sync + 'static`.
///
/// ```
/// use quick_web_base::{Error, bail_system};
///
/// fn run() -> Result<u32, Error> {
///     bail_system!(std::io::Error::other("boom"));
/// }
///
/// assert_eq!(run().unwrap_err().layer(), "system");
/// ```
#[macro_export]
macro_rules! bail_system {
    ($error:expr) => {
        return ::std::result::Result::Err($crate::Error::system($error))
    };
}

/// Builds a `Service`-layer error and returns it early from the current
/// function.
///
/// Expands to `return Err(Error::service(error))`; reserved for framework
/// / middleware code.
///
/// ```
/// use quick_web_base::{Error, bail_service};
///
/// fn run() -> Result<u32, Error> {
///     bail_service!(std::io::Error::other("rejected"));
/// }
///
/// assert_eq!(run().unwrap_err().layer(), "service");
/// ```
#[macro_export]
macro_rules! bail_service {
    ($error:expr) => {
        return ::std::result::Result::Err($crate::Error::service($error))
    };
}

/// Builds a `Resource`-layer error and returns it early from the current
/// function.
///
/// Expands to `return Err(Error::resource(error))`.
///
/// ```
/// use quick_web_base::{Error, bail_resource};
///
/// fn run() -> Result<u32, Error> {
///     bail_resource!(std::io::Error::other("no file"));
/// }
///
/// assert_eq!(run().unwrap_err().layer(), "resource");
/// ```
#[macro_export]
macro_rules! bail_resource {
    ($error:expr) => {
        return ::std::result::Result::Err($crate::Error::resource($error))
    };
}

/// Builds a `RemoteResource`-layer error and returns it early from the current
/// function.
///
/// Expands to `return Err(Error::remote_resource(error))`.
///
/// ```
/// use quick_web_base::{Error, bail_remote_resource};
///
/// fn run() -> Result<u32, Error> {
///     bail_remote_resource!(std::io::Error::other("db down"));
/// }
///
/// assert_eq!(run().unwrap_err().layer(), "remote_resource");
/// ```
#[macro_export]
macro_rules! bail_remote_resource {
    ($error:expr) => {
        return ::std::result::Result::Err($crate::Error::remote_resource($error))
    };
}

/// Builds a `Validation`-layer error and returns it early from the current
/// function.
///
/// Accepts anything convertible into [`ValidationError`](crate::ValidationError)
/// (a `ValidationError`, a summary `String` / `&str`, and so on), matching
/// [`Error::validation`](crate::Error::validation).
///
/// ```
/// use quick_web_base::{ValidationError, Error, bail_validation};
///
/// fn run() -> Result<u32, Error> {
///     let validation = ValidationError::new().required("email", false);
///     bail_validation!(validation);
/// }
///
/// assert_eq!(run().unwrap_err().layer(), "validation");
/// ```
#[macro_export]
macro_rules! bail_validation {
    ($error:expr) => {
        return ::std::result::Result::Err($crate::Error::validation($error))
    };
}

/// Builds an `Auth`-layer error and returns it early from the current function.
///
/// The error type must implement [`AuthError`](crate::AuthError); expands to
/// `return Err(Error::auth(error))`.
///
/// ```
/// use quick_web_base::{AuthError, Error, bail_auth};
///
/// #[derive(Debug)]
/// struct Forbidden;
///
/// impl std::fmt::Display for Forbidden {
///     fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
///         formatter.write_str("forbidden")
///     }
/// }
///
/// impl std::error::Error for Forbidden {}
/// impl AuthError for Forbidden {}
///
/// fn run() -> Result<u32, Error> {
///     bail_auth!(Forbidden);
/// }
///
/// assert_eq!(run().unwrap_err().layer(), "auth");
/// ```
#[macro_export]
macro_rules! bail_auth {
    ($error:expr) => {
        return ::std::result::Result::Err($crate::Error::auth($error))
    };
}

/// Builds a `Business`-layer error and returns it early from the current
/// function.
///
/// The error type must implement [`BusinessError`](crate::BusinessError);
/// expands to `return Err(Error::business(error))`.
///
/// ```
/// use quick_web_base::{BusinessError, Error, bail_business};
///
/// #[derive(Debug)]
/// struct OrderClosed {
///     id: u32,
/// }
///
/// impl std::fmt::Display for OrderClosed {
///     fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
///         write!(formatter, "order {} is closed", self.id)
///     }
/// }
///
/// impl std::error::Error for OrderClosed {}
/// impl BusinessError for OrderClosed {}
///
/// fn run() -> Result<u32, Error> {
///     bail_business!(OrderClosed { id: 7 });
/// }
///
/// assert_eq!(run().unwrap_err().layer(), "business");
/// ```
#[macro_export]
macro_rules! bail_business {
    ($error:expr) => {
        return ::std::result::Result::Err($crate::Error::business($error))
    };
}
