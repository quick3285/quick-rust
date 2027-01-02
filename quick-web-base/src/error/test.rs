use std::error::Error as _;

use super::*;
use crate::test_support::ensure_eq;
use crate::{
    auth, bail_auth, bail_business, bail_remote_resource, bail_resource, bail_service, bail_system,
    bail_validation, business, remote_resource, resource, service, system,
};

fn io_cause() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::PermissionDenied, "disk locked")
}

#[derive(Debug, PartialEq, Eq)]
struct Forbidden;

impl std::fmt::Display for Forbidden {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("forbidden")
    }
}

impl std::error::Error for Forbidden {}

impl AuthError for Forbidden {}

#[derive(Debug, PartialEq, Eq)]
struct OrderClosed {
    id: u32,
}

impl std::fmt::Display for OrderClosed {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "order {} closed", self.id)
    }
}

impl std::error::Error for OrderClosed {}

impl BusinessError for OrderClosed {}

fn io_step() -> Result<u32, std::io::Error> {
    Ok(4)
}

fn io_fail() -> Result<u32, std::io::Error> {
    Err(std::io::Error::other("boom"))
}

fn auth_fail() -> Result<u32, Forbidden> {
    Err(Forbidden)
}

fn business_step() -> Result<u32, OrderClosed> {
    Ok(2)
}

fn business_fail() -> Result<u32, OrderClosed> {
    Err(OrderClosed { id: 9 })
}

fn inside_system_fail() -> Result<u32, Error> {
    Ok(system!(io_fail()?))
}

fn inside_service_fail() -> Result<u32, Error> {
    Ok(service!(io_fail()?))
}

fn inside_resource_fail() -> Result<u32, Error> {
    Ok(resource!(io_fail()?))
}

fn inside_remote_resource_fail() -> Result<u32, Error> {
    Ok(remote_resource!(io_fail()?))
}

fn inside_auth_fail() -> Result<u32, Error> {
    Ok(auth!(auth_fail()?))
}

fn inside_business_fail() -> Result<u32, Error> {
    Ok(business!(business_fail()?))
}

#[test]
fn wrapper_layers_box_and_preserve_sources() -> Result<(), String> {
    let cases = [
        (
            "system",
            "system error: disk locked",
            true,
            Error::system(io_cause()),
        ),
        (
            "service",
            "service error: disk locked",
            false,
            Error::service(io_cause()),
        ),
        (
            "resource",
            "resource error: disk locked",
            true,
            Error::resource(io_cause()),
        ),
        (
            "remote_resource",
            "remote resource error: disk locked",
            true,
            Error::remote_resource(io_cause()),
        ),
    ];
    for (layer, display, server_fault, error) in cases {
        ensure_eq(error.layer(), layer)?;
        ensure_eq(error.is_server_fault(), server_fault)?;
        ensure_eq(error.to_string().as_str(), display)?;
        let source = error.source().ok_or("missing source")?;
        ensure_eq(source.to_string().as_str(), "disk locked")?;
        ensure_eq(source.downcast_ref::<std::io::Error>().is_some(), true)?;
        ensure_eq(error.issues().is_empty(), true)?;
    }
    Ok(())
}

#[test]
fn validation_rules_collect_issues_with_flat_inputs() -> Result<(), String> {
    let validation = ValidationError::new()
        .required("email", false)
        .required("name", true)
        .min_len("password", 3, 8)
        .max_len("nickname", 9, 5)
        .range("age", 200, 1, 120)
        .allowed("role", &"guest", &["user", "admin"])
        .invalid_type("count")
        .invalid_format("phone");

    ensure_eq(validation.is_empty(), false)?;
    ensure_eq(validation.issues().len(), 7)?;
    ensure_eq(validation.issues()[0].field(), "email")?;
    ensure_eq(validation.issues()[0].reason(), ValidationReason::Missing)?;
    ensure_eq(validation.issues()[0].args().len(), 0)?;
    ensure_eq(
        validation.issues()[1].args(),
        &[("min", "8".to_string())][..],
    )?;
    ensure_eq(
        validation.issues()[2].args(),
        &[("max", "5".to_string())][..],
    )?;
    ensure_eq(
        validation.issues()[3].args(),
        &[("min", "1".to_string()), ("max", "120".to_string())][..],
    )?;

    let messages: Vec<String> = validation
        .issues()
        .iter()
        .map(FieldIssue::resolved_message)
        .collect();
    ensure_eq(messages[0].as_str(), "is required")?;
    ensure_eq(messages[1].as_str(), "must be at least 8 characters")?;
    ensure_eq(messages[2].as_str(), "must be at most 5 characters")?;
    ensure_eq(messages[3].as_str(), "must be between 1 and 120")?;
    ensure_eq(messages[4].as_str(), "is not allowed")?;
    ensure_eq(messages[5].as_str(), "has invalid type")?;
    ensure_eq(messages[6].as_str(), "has invalid format")?;

    ensure_eq(validation.message().as_str(), "invalid request parameters")?;
    ensure_eq(
        validation.to_string().as_str(),
        "validation failed: email missing, password too_short, nickname too_long, age out_of_range, role not_allowed, count invalid_type, phone invalid_format",
    )?;

    let wrapped = Error::validation(validation.clone());
    ensure_eq(wrapped.layer(), "validation")?;
    ensure_eq(wrapped.is_server_fault(), false)?;
    ensure_eq(wrapped.issues().len(), 7)?;
    ensure_eq(wrapped.source().is_some(), false)?;
    ensure_eq(wrapped.to_string().starts_with("validation error: "), true)?;

    let passed = ValidationError::new()
        .required("name", true)
        .min_len("password", 8, 8)
        .max_len("password", 8, 8)
        .range("age", 120, 1, 120)
        .allowed("role", &"user", &["user", "admin"])
        .check("token", true, ValidationReason::Missing);
    ensure_eq(passed.is_empty(), true)?;
    ensure_eq(passed.message().as_str(), "invalid request parameters")?;

    let failed_check = ValidationError::new().check("token", false, ValidationReason::InvalidType);
    ensure_eq(failed_check.issues().len(), 1)?;
    ensure_eq(
        failed_check.issues()[0].reason(),
        ValidationReason::InvalidType,
    )?;
    Ok(())
}

#[test]
fn validation_message_overrides_and_flat_message_input() -> Result<(), String> {
    let issue = FieldIssue::new("password", ValidationReason::TooShort)
        .with_arg("min", "8")
        .with_arg("max", "12");
    ensure_eq(
        issue.resolved_message().as_str(),
        "must be at least 8 characters",
    )?;
    ensure_eq(issue.override_message(), None)?;

    let overridden = issue.clone().with_message("too short");
    ensure_eq(overridden.resolved_message().as_str(), "too short")?;
    ensure_eq(overridden.override_message(), Some("too short"))?;

    let summary = ValidationError::from_issue(FieldIssue::new("email", ValidationReason::Missing))
        .with_message("check your input");
    ensure_eq(summary.message().as_str(), "check your input")?;
    ensure_eq(summary.override_message(), Some("check your input"))?;
    ensure_eq(
        summary.to_string().as_str(),
        "validation failed: check your input: email missing",
    )?;

    let from_str = Error::validation("bad input");
    ensure_eq(from_str.layer(), "validation")?;
    match from_str {
        Error::Validation(validation) => {
            ensure_eq(validation.issues().len(), 0)?;
            ensure_eq(validation.message().as_str(), "bad input")?;
        }
        other => return Err(format!("unexpected layer {}", other.layer())),
    }

    let from_string = Error::from(ValidationError::from(String::from("another message")));
    ensure_eq(from_string.layer(), "validation")?;
    Ok(())
}

#[test]
fn upper_layer_error_types_are_provided_by_callers() -> Result<(), String> {
    let auth = Error::auth(Forbidden);
    ensure_eq(auth.layer(), "auth")?;
    ensure_eq(auth.is_server_fault(), false)?;
    ensure_eq(
        auth.source()
            .ok_or("missing auth source")?
            .to_string()
            .as_str(),
        "forbidden",
    )?;
    ensure_eq(
        auth.source()
            .and_then(|source| source.downcast_ref::<Forbidden>())
            .is_some(),
        true,
    )?;

    let business = Error::business(OrderClosed { id: 7 });
    ensure_eq(business.layer(), "business")?;
    ensure_eq(business.is_server_fault(), false)?;
    let source = business.source().ok_or("missing business source")?;
    ensure_eq(source.to_string().as_str(), "order 7 closed")?;
    let payload = source
        .downcast_ref::<OrderClosed>()
        .ok_or("source is not OrderClosed")?;
    ensure_eq(payload, &OrderClosed { id: 7 })?;
    Ok(())
}

#[test]
fn layer_macros_support_question_mark_inside_and_outside() -> Result<(), String> {
    fn inside() -> Result<u32, Error> {
        let a = system!(io_step()?);
        let b = service!(io_step()?);
        let c = resource!(io_step()?);
        let d = remote_resource!(io_step()?);
        let e = business!(business_step()?);
        Ok(a + b + c + d + e)
    }

    fn outside() -> Result<u32, Error> {
        let a = system!(io_step())?;
        let b = service!(io_step())?;
        let c = resource!(io_step())?;
        let d = remote_resource!(io_step())?;
        let e = business!(business_step())?;
        Ok(a + b + c + d + e)
    }

    fn plain() -> Result<u32, Error> {
        system!(io_step())
    }

    ensure_eq(inside().map_err(|error| error.to_string())?, 18)?;
    ensure_eq(outside().map_err(|error| error.to_string())?, 18)?;
    ensure_eq(plain().map_err(|error| error.to_string())?, 4)?;

    let cases = [
        ("system", system!(io_fail()).unwrap_err()),
        ("service", service!(io_fail()).unwrap_err()),
        ("resource", resource!(io_fail()).unwrap_err()),
        ("remote_resource", remote_resource!(io_fail()).unwrap_err()),
        ("auth", auth!(auth_fail()).unwrap_err()),
        ("business", business!(business_fail()).unwrap_err()),
    ];
    for (layer, error) in cases {
        ensure_eq(error.layer(), layer)?;
        ensure_eq(error.source().is_some(), true)?;
    }

    ensure_eq(inside_system_fail().unwrap_err().layer(), "system")?;
    ensure_eq(inside_service_fail().unwrap_err().layer(), "service")?;
    ensure_eq(inside_resource_fail().unwrap_err().layer(), "resource")?;
    ensure_eq(
        inside_remote_resource_fail().unwrap_err().layer(),
        "remote_resource",
    )?;
    ensure_eq(inside_auth_fail().unwrap_err().layer(), "auth")?;
    ensure_eq(inside_business_fail().unwrap_err().layer(), "business")?;

    let business = business!(business_fail()).unwrap_err();
    ensure_eq(
        business
            .source()
            .ok_or("missing business source")?
            .to_string()
            .as_str(),
        "order 9 closed",
    )?;
    ensure_eq(
        system!(io_fail())
            .unwrap_err()
            .source()
            .ok_or("missing system source")?
            .to_string()
            .as_str(),
        "boom",
    )?;
    Ok(())
}

#[test]
fn bail_macros_return_named_layer_from_current_function() -> Result<(), String> {
    fn bail_system_case(flag: bool) -> Result<u32, Error> {
        if flag {
            bail_system!(io_cause());
        }
        Ok(1)
    }

    fn bail_service_case(flag: bool) -> Result<u32, Error> {
        if flag {
            bail_service!(io_cause());
        }
        Ok(1)
    }

    fn bail_resource_case(flag: bool) -> Result<u32, Error> {
        if flag {
            bail_resource!(io_cause());
        }
        Ok(1)
    }

    fn bail_remote_resource_case(flag: bool) -> Result<u32, Error> {
        if flag {
            bail_remote_resource!(io_cause());
        }
        Ok(1)
    }

    fn bail_validation_case(flag: bool) -> Result<u32, Error> {
        if flag {
            bail_validation!(ValidationError::new().required("email", false));
        }
        Ok(1)
    }

    fn bail_auth_case(flag: bool) -> Result<u32, Error> {
        if flag {
            bail_auth!(Forbidden);
        }
        Ok(1)
    }

    fn bail_business_case(flag: bool) -> Result<u32, Error> {
        if flag {
            bail_business!(OrderClosed { id: 9 });
        }
        Ok(1)
    }

    let cases = [
        ("system", bail_system_case(true).unwrap_err()),
        ("service", bail_service_case(true).unwrap_err()),
        ("resource", bail_resource_case(true).unwrap_err()),
        (
            "remote_resource",
            bail_remote_resource_case(true).unwrap_err(),
        ),
        ("validation", bail_validation_case(true).unwrap_err()),
        ("auth", bail_auth_case(true).unwrap_err()),
        ("business", bail_business_case(true).unwrap_err()),
    ];
    for (layer, error) in cases {
        ensure_eq(error.layer(), layer)?;
    }

    ensure_eq(
        bail_system_case(false).map_err(|error| error.to_string())?,
        1,
    )?;
    ensure_eq(
        bail_service_case(false).map_err(|error| error.to_string())?,
        1,
    )?;
    ensure_eq(
        bail_resource_case(false).map_err(|error| error.to_string())?,
        1,
    )?;
    ensure_eq(
        bail_remote_resource_case(false).map_err(|error| error.to_string())?,
        1,
    )?;
    ensure_eq(
        bail_validation_case(false).map_err(|error| error.to_string())?,
        1,
    )?;
    ensure_eq(bail_auth_case(false).map_err(|error| error.to_string())?, 1)?;
    ensure_eq(
        bail_business_case(false).map_err(|error| error.to_string())?,
        1,
    )?;

    let system = bail_system_case(true).unwrap_err();
    let source = system.source().ok_or("missing system source")?;
    ensure_eq(source.to_string().as_str(), "disk locked")?;

    let validation = bail_validation_case(true).unwrap_err();
    ensure_eq(validation.issues().len(), 1)?;
    ensure_eq(validation.issues()[0].field(), "email")?;

    let business = bail_business_case(true).unwrap_err();
    let source = business.source().ok_or("missing business source")?;
    ensure_eq(
        source.downcast_ref::<OrderClosed>(),
        Some(&OrderClosed { id: 9 }),
    )?;
    Ok(())
}
