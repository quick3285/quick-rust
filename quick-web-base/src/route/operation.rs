//! The transport-neutral [`Operation`]: a named handler with typed input and
//! output erased behind a JSON payload boundary.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::error::{Error, ValidationError};
use crate::route::{RequestContext, RouteError};

type OperationFuture = Pin<Box<dyn Future<Output = Result<Value, Error>> + Send + 'static>>;
type ErasedHandler = dyn Fn(Value, RequestContext) -> OperationFuture + Send + Sync + 'static;

/// A named handler registered in the [`Web`](crate::Web) operation registry.
///
/// An operation is transport-neutral: it knows only a name, a typed input
/// (`DeserializeOwned` from the primary payload), a typed output (`Serialize`
/// to the neutral payload), and the [`RequestContext`]. Capability modules
/// (`quick-web-http`, `quick-web-socket`) bind their transport routes to
/// operation names and call [`call`](Self::call).
pub struct Operation {
    name: String,
    handler: Arc<ErasedHandler>,
}

impl fmt::Debug for Operation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Operation")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

impl Operation {
    /// Creates an operation named `name` backed by `handler`.
    ///
    /// `I` is deserialized from the primary payload (`()` with a `null`
    /// payload for operations without input); `O` is serialized to the neutral
    /// output. A payload that cannot be deserialized becomes a `Validation`
    /// error; a handler that fails keeps its [`Error`] unchanged; an output
    /// that cannot be serialized becomes a `System` error.
    pub fn new<I, O, F, Fut>(name: impl Into<String>, handler: F) -> Self
    where
        I: DeserializeOwned,
        O: Serialize,
        F: Fn(I, RequestContext) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<O, Error>> + Send + 'static,
    {
        let name = name.into();
        let label = name.clone();
        let handler: Arc<ErasedHandler> = Arc::new(move |payload, ctx| {
            let label = label.clone();
            match serde_json::from_value::<I>(payload) {
                Ok(input) => {
                    let future = handler(input, ctx);
                    Box::pin(async move {
                        let output = future.await?;
                        serde_json::to_value(output).map_err(|error| {
                            Error::system(RouteError::OutputNotSerializable {
                                operation: label,
                                message: error.to_string(),
                            })
                        })
                    })
                }
                Err(error) => {
                    let validation =
                        ValidationError::from(format!("invalid request payload: {error}"));
                    Box::pin(async move { Err(Error::validation(validation)) })
                }
            }
        });
        Self { name, handler }
    }

    /// The operation name used by capability modules for binding.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Runs the handler with a neutral payload and context.
    ///
    /// The returned future is `Send` so adapters can spawn it.
    pub fn call(
        &self,
        payload: Value,
        ctx: RequestContext,
    ) -> Pin<Box<dyn Future<Output = Result<Value, Error>> + Send + 'static>> {
        (self.handler)(payload, ctx)
    }
}
