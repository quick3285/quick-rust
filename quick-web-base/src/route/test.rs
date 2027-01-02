use serde::ser::Serializer;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::*;
use crate::Web;
use crate::error::{Error, ValidationReason};
use crate::test_support::ensure_eq;

#[derive(Debug, Deserialize)]
struct CreateInput {
    name: String,
}

#[derive(Debug, Serialize)]
struct CreateOutput {
    id: u32,
    name: String,
}

async fn create(input: CreateInput, ctx: RequestContext) -> Result<CreateOutput, Error> {
    Ok(CreateOutput {
        id: ctx.param_as::<u32>("id").unwrap_or(7),
        name: format!("{}-{}", ctx.param("tenant").unwrap_or("none"), input.name),
    })
}

async fn ping(_: (), _ctx: RequestContext) -> Result<&'static str, Error> {
    Ok("pong")
}

struct Unserializable;

impl Serialize for Unserializable {
    fn serialize<S: Serializer>(&self, _serializer: S) -> Result<S::Ok, S::Error> {
        Err(serde::ser::Error::custom("cannot serialize"))
    }
}

fn route_error(error: &Error) -> Result<&RouteError, String> {
    let source = std::error::Error::source(error).ok_or("missing route error source")?;
    source
        .downcast_ref::<RouteError>()
        .ok_or_else(|| format!("unexpected error source: {source}"))
}

#[tokio::test]
async fn registers_and_calls_operation() -> Result<(), String> {
    let web = Web::new();
    web.register(Operation::new("order.create", create))
        .map_err(|error| error.to_string())?;
    ensure_eq(web.operations().len(), 1)?;

    let operation = web
        .operation("order.create")
        .map_err(|error| error.to_string())?;
    ensure_eq(operation.name(), "order.create")?;

    let ctx = RequestContext::new(Transport::new("http"))
        .with_request_id("req-1")
        .with_param("tenant", "acme")
        .with_param("id", "42");
    let output = operation
        .call(json!({"name": "demo"}), ctx)
        .await
        .map_err(|error| error.to_string())?;
    ensure_eq(output, json!({"id": 42, "name": "acme-demo"}))?;
    Ok(())
}

#[test]
fn rejects_duplicate_and_invalid_names() -> Result<(), String> {
    let web = Web::new();
    web.register(Operation::new("dup", ping))
        .map_err(|error| error.to_string())?;

    let duplicate = web
        .register(Operation::new("dup", ping))
        .expect_err("duplicate registration must fail");
    ensure_eq(duplicate.layer(), "system")?;
    ensure_eq(
        route_error(&duplicate)?,
        &RouteError::DuplicateOperation {
            name: "dup".to_string(),
        },
    )?;

    for name in ["", "has space", "line\nbreak"] {
        let error = web
            .register(Operation::new(name, ping))
            .expect_err("invalid name must fail");
        ensure_eq(error.layer(), "system")?;
        ensure_eq(
            route_error(&error)?,
            &RouteError::InvalidOperationName {
                name: name.to_string(),
            },
        )?;
    }

    let missing = web
        .operation("missing")
        .expect_err("missing operation must fail");
    ensure_eq(missing.layer(), "system")?;
    ensure_eq(
        route_error(&missing)?,
        &RouteError::OperationNotFound {
            name: "missing".to_string(),
        },
    )?;
    Ok(())
}

#[tokio::test]
async fn invalid_payload_is_a_validation_error() -> Result<(), String> {
    let web = Web::new();
    web.register(Operation::new("order.create", create))
        .map_err(|error| error.to_string())?;
    let operation = web
        .operation("order.create")
        .map_err(|error| error.to_string())?;

    let error = operation
        .call(
            json!({"wrong": 1}),
            RequestContext::new(Transport::new("socket")),
        )
        .await
        .expect_err("payload without `name` must fail validation");
    ensure_eq(error.layer(), "validation")?;
    let Error::Validation(validation) = &error else {
        return Err(format!("expected validation variant, got {error:?}"));
    };
    ensure_eq(validation.issues().is_empty(), true)?;
    let message = validation.override_message().ok_or("missing summary")?;
    if !message.contains("invalid request payload") {
        return Err(format!("unexpected summary message: {message}"));
    }
    Ok(())
}

#[tokio::test]
async fn unit_input_round_trips_and_bad_output_is_system_error() -> Result<(), String> {
    let web = Web::new();
    web.register(Operation::new("ping", ping))
        .map_err(|error| error.to_string())?;
    web.register(Operation::new(
        "bad.output",
        |_: (), _: RequestContext| async { Ok::<_, Error>(Unserializable) },
    ))
    .map_err(|error| error.to_string())?;

    let ping = web.operation("ping").map_err(|error| error.to_string())?;
    let output = ping
        .call(Value::Null, RequestContext::new(Transport::new("socket")))
        .await
        .map_err(|error| error.to_string())?;
    ensure_eq(output, json!("pong"))?;

    let bad = web
        .operation("bad.output")
        .map_err(|error| error.to_string())?;
    let error = bad
        .call(Value::Null, RequestContext::new(Transport::new("http")))
        .await
        .expect_err("unserializable output must fail");
    ensure_eq(error.layer(), "system")?;
    match route_error(&error)? {
        RouteError::OutputNotSerializable { operation, message } => {
            ensure_eq(operation.as_str(), "bad.output")?;
            ensure_eq(message.as_str(), "cannot serialize")?;
        }
        other => return Err(format!("unexpected route error: {other:?}")),
    }
    Ok(())
}

#[test]
fn context_params_extensions_and_request_ids() -> Result<(), String> {
    let first = RequestContext::new(Transport::new("http"));
    let second = RequestContext::new(Transport::new("socket"));
    if first.request_id().is_empty() || first.request_id() == second.request_id() {
        return Err("request ids must be non-empty and unique".to_string());
    }
    ensure_eq(first.transport().as_str(), "http")?;
    ensure_eq(second.transport().as_str(), "socket")?;
    ensure_eq(Transport::new("grpc").as_str(), "grpc")?;

    #[derive(Debug, PartialEq)]
    struct User {
        id: u32,
    }

    let ctx = first
        .with_request_id("req-1")
        .with_param("limit", "25")
        .with_param("bad", "abc")
        .with_extension(User { id: 9 });
    ensure_eq(ctx.request_id(), "req-1")?;
    ensure_eq(ctx.param("limit"), Some("25"))?;
    ensure_eq(ctx.param("missing"), None)?;
    ensure_eq(
        ctx.param_as::<u32>("limit")
            .map_err(|error| error.to_string())?,
        25,
    )?;

    let missing = ctx.param_as::<u32>("missing").unwrap_err();
    ensure_eq(missing.layer(), "validation")?;
    ensure_eq(missing.issues()[0].reason(), ValidationReason::Missing)?;
    ensure_eq(missing.issues()[0].field(), "missing")?;

    let invalid = ctx.param_as::<u32>("bad").unwrap_err();
    ensure_eq(invalid.layer(), "validation")?;
    ensure_eq(
        invalid.issues()[0].reason(),
        ValidationReason::InvalidFormat,
    )?;

    ensure_eq(ctx.extension::<User>(), Some(&User { id: 9 }))?;
    ensure_eq(ctx.extension::<String>(), None)?;
    Ok(())
}

#[test]
fn init_registers_web_once() -> Result<(), String> {
    if crate::try_global().is_some() {
        return Err("web is unexpectedly registered before init()".to_string());
    }
    let installed = crate::init().map_err(|error| error.to_string())?;
    let repeated = crate::init().map_err(|error| error.to_string())?;
    if !std::ptr::eq(installed, repeated) {
        return Err("init() returned a different instance".to_string());
    }
    if !std::ptr::eq(crate::global(), installed) {
        return Err("global() returned a different instance".to_string());
    }
    installed
        .register(Operation::new("module.ping", ping))
        .map_err(|error| error.to_string())?;
    ensure_eq(installed.operation("module.ping").is_ok(), true)?;
    Ok(())
}
