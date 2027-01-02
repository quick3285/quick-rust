//! Message keys owned by the `web` module.
//!
//! Every constant pairs a stable key with its built-in English default. The
//! keys are loaded from `[web].langFile` (or `[lang.web].langFile`) through
//! `quick-base-lang`; without a loaded translation the built-in default is
//! used.
//!
//! `quick-web-base` owns only the validation-model messages here. Codes,
//! caller-facing messages for other layers, and masking belong to the response
//! contract implemented by capability modules.

use quick_base_lang::LangText;

/// Validation error: summary message for invalid request parameters.
pub const ERROR_VALIDATION_FAILED: LangText = LangText::new(
    "web",
    "error.validation_failed",
    "invalid request parameters",
);

/// Validation reason: a required field is absent.
pub const VALIDATION_MISSING: LangText = LangText::new("web", "validation.missing", "is required");
/// Validation reason: the field value has the wrong type.
pub const VALIDATION_INVALID_TYPE: LangText =
    LangText::new("web", "validation.invalid_type", "has invalid type");
/// Validation reason: the field value has the wrong format.
pub const VALIDATION_INVALID_FORMAT: LangText =
    LangText::new("web", "validation.invalid_format", "has invalid format");
/// Validation reason: the field value is shorter than `{min}`.
pub const VALIDATION_TOO_SHORT: LangText = LangText::new(
    "web",
    "validation.too_short",
    "must be at least {min} characters",
);
/// Validation reason: the field value is longer than `{max}`.
pub const VALIDATION_TOO_LONG: LangText = LangText::new(
    "web",
    "validation.too_long",
    "must be at most {max} characters",
);
/// Validation reason: the field value is outside `{min}..={max}`.
pub const VALIDATION_OUT_OF_RANGE: LangText = LangText::new(
    "web",
    "validation.out_of_range",
    "must be between {min} and {max}",
);
/// Validation reason: the field value is not in the allowed set.
pub const VALIDATION_NOT_ALLOWED: LangText =
    LangText::new("web", "validation.not_allowed", "is not allowed");
