//! Validation rules, field issues, and the `Validation` layer payload.
//!
//! Validation is a separate rule system: an error is built from a list of
//! field issues (never fail-fast) plus an optional summary message. Rule
//! methods take flat, positional inputs such as `(field, len, min)` so the
//! call site reads as a rule list:
//!
//! ```
//! use quick_web_base::Error;
//! use quick_web_base::ValidationError;
//!
//! let validation = ValidationError::new()
//!     .required("email", true)
//!     .min_len("password", 3, 8)
//!     .range("age", 200, 1, 120);
//!
//! assert_eq!(validation.issues().len(), 2);
//! let error = Error::validation(validation);
//! assert_eq!(error.layer(), "validation");
//! ```
//!
//! Issue messages resolve through `quick-base-lang` using the
//! `validation.<reason>` keys (and the `error.validation_failed` summary key)
//! from the `web` module; an issue-level or summary message override is final
//! and never looked up.

use std::fmt;

use quick_base_lang::LangText;

use crate::lang;

/// Stable reason code explaining why a field is invalid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ValidationReason {
    /// A required field or item is absent.
    Missing,
    /// The value cannot be converted to the expected type.
    InvalidType,
    /// The value does not match the expected format.
    InvalidFormat,
    /// The value is shorter (or smaller) than allowed.
    TooShort,
    /// The value is longer (or larger) than allowed.
    TooLong,
    /// The value is outside the allowed range.
    OutOfRange,
    /// The value is not one of the allowed options.
    NotAllowed,
}

impl ValidationReason {
    /// Every reason in definition order.
    pub const ALL: [ValidationReason; 7] = [
        Self::Missing,
        Self::InvalidType,
        Self::InvalidFormat,
        Self::TooShort,
        Self::TooLong,
        Self::OutOfRange,
        Self::NotAllowed,
    ];

    /// Stable `snake_case` code.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::InvalidType => "invalid_type",
            Self::InvalidFormat => "invalid_format",
            Self::TooShort => "too_short",
            Self::TooLong => "too_long",
            Self::OutOfRange => "out_of_range",
            Self::NotAllowed => "not_allowed",
        }
    }

    /// Message key (`validation.<reason>`) and built-in English default.
    pub(crate) const fn lang(self) -> LangText {
        match self {
            Self::Missing => lang::VALIDATION_MISSING,
            Self::InvalidType => lang::VALIDATION_INVALID_TYPE,
            Self::InvalidFormat => lang::VALIDATION_INVALID_FORMAT,
            Self::TooShort => lang::VALIDATION_TOO_SHORT,
            Self::TooLong => lang::VALIDATION_TOO_LONG,
            Self::OutOfRange => lang::VALIDATION_OUT_OF_RANGE,
            Self::NotAllowed => lang::VALIDATION_NOT_ALLOWED,
        }
    }
}

impl fmt::Display for ValidationReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// One invalid field in a request.
///
/// Arguments are constraint parameters only (for example `min = 8`), never the
/// raw user input. A single issue may override its message; otherwise the
/// message resolves from the reason's `LangText` template with arguments
/// available as `{name}` placeholders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldIssue {
    field: String,
    reason: ValidationReason,
    args: Vec<(&'static str, String)>,
    message: Option<String>,
}

impl FieldIssue {
    /// Creates an issue for `field` with `reason`.
    ///
    /// `field` may be a nested path such as `items[0].price`.
    pub fn new(field: impl Into<String>, reason: ValidationReason) -> Self {
        Self {
            field: field.into(),
            reason,
            args: Vec::new(),
            message: None,
        }
    }

    /// Adds a template argument (available as `{name}` in the message).
    pub fn with_arg(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.args.push((name, value.into()));
        self
    }

    /// Overrides the issue message; the override is final and not looked up
    /// in language files.
    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        self.message = Some(message.into());
        self
    }

    /// Field path this issue refers to.
    pub fn field(&self) -> &str {
        &self.field
    }

    /// Stable reason code.
    pub fn reason(&self) -> ValidationReason {
        self.reason
    }

    /// Template arguments, if any.
    pub fn args(&self) -> &[(&'static str, String)] {
        &self.args
    }

    /// Explicit message override, if any.
    pub fn override_message(&self) -> Option<&str> {
        self.message.as_deref()
    }

    /// Resolves the issue message through `quick-base-lang` (or the explicit
    /// override), interpolating arguments into `{name}` placeholders.
    pub fn resolved_message(&self) -> String {
        if let Some(message) = &self.message {
            return message.clone();
        }
        let args: Vec<(&str, &str)> = self
            .args
            .iter()
            .map(|(name, value)| (*name, value.as_str()))
            .collect();
        quick_base_lang::text_with(self.reason.lang(), &args)
    }
}

/// Collection of field issues returned together (not fail-fast) plus an
/// optional summary message.
///
/// Rule methods take flat positional arguments, collect only failed rules, and
/// return `Self` so checks can be chained. Use [`ValidationError::is_empty`] to
/// decide whether a request passed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ValidationError {
    issues: Vec<FieldIssue>,
    message: Option<String>,
}

impl ValidationError {
    /// Creates an empty collection.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a collection with a single issue.
    pub fn from_issue(issue: FieldIssue) -> Self {
        Self {
            issues: vec![issue],
            message: None,
        }
    }

    /// Appends an issue.
    pub fn with_issue(mut self, issue: FieldIssue) -> Self {
        self.issues.push(issue);
        self
    }

    /// Appends several issues.
    pub fn with_issues(mut self, issues: impl IntoIterator<Item = FieldIssue>) -> Self {
        self.issues.extend(issues);
        self
    }

    /// Overrides the summary message; the override is final and not looked up
    /// in language files.
    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        self.message = Some(message.into());
        self
    }

    /// Field issues collected so far.
    pub fn issues(&self) -> &[FieldIssue] {
        &self.issues
    }

    /// Explicit summary message override, if any.
    pub fn override_message(&self) -> Option<&str> {
        self.message.as_deref()
    }

    /// Whether no issues were collected.
    pub fn is_empty(&self) -> bool {
        self.issues.is_empty()
    }

    /// Resolves the summary message through `quick-base-lang` (or the
    /// override).
    pub fn message(&self) -> String {
        match &self.message {
            Some(message) => message.clone(),
            None => quick_base_lang::text(lang::ERROR_VALIDATION_FAILED),
        }
    }

    /// Generic rule: records a `reason` issue when `passed` is `false`.
    pub fn check(self, field: impl Into<String>, passed: bool, reason: ValidationReason) -> Self {
        if passed {
            self
        } else {
            self.with_issue(FieldIssue::new(field, reason))
        }
    }

    /// Requires `present` to be `true`; otherwise adds a `missing` issue.
    pub fn required(self, field: impl Into<String>, present: bool) -> Self {
        self.check(field, present, ValidationReason::Missing)
    }

    /// Adds an `invalid_type` issue for `field`.
    pub fn invalid_type(self, field: impl Into<String>) -> Self {
        self.with_issue(FieldIssue::new(field, ValidationReason::InvalidType))
    }

    /// Adds an `invalid_format` issue for `field`.
    pub fn invalid_format(self, field: impl Into<String>) -> Self {
        self.with_issue(FieldIssue::new(field, ValidationReason::InvalidFormat))
    }

    /// Requires `len >= min`; otherwise adds a `too_short` issue carrying
    /// `{min}`.
    pub fn min_len(self, field: impl Into<String>, len: usize, min: usize) -> Self {
        if len >= min {
            self
        } else {
            self.with_issue(
                FieldIssue::new(field, ValidationReason::TooShort).with_arg("min", min.to_string()),
            )
        }
    }

    /// Requires `len <= max`; otherwise adds a `too_long` issue carrying
    /// `{max}`.
    pub fn max_len(self, field: impl Into<String>, len: usize, max: usize) -> Self {
        if len <= max {
            self
        } else {
            self.with_issue(
                FieldIssue::new(field, ValidationReason::TooLong).with_arg("max", max.to_string()),
            )
        }
    }

    /// Requires `min <= value <= max`; otherwise adds an `out_of_range` issue
    /// carrying `{min}` and `{max}`.
    pub fn range<T>(self, field: impl Into<String>, value: T, min: T, max: T) -> Self
    where
        T: PartialOrd + fmt::Display,
    {
        if value >= min && value <= max {
            self
        } else {
            self.with_issue(
                FieldIssue::new(field, ValidationReason::OutOfRange)
                    .with_arg("min", min.to_string())
                    .with_arg("max", max.to_string()),
            )
        }
    }

    /// Requires `allowed` to contain `value`; otherwise adds a `not_allowed`
    /// issue.
    pub fn allowed<T>(self, field: impl Into<String>, value: &T, allowed: &[T]) -> Self
    where
        T: PartialEq + fmt::Display,
    {
        if allowed.contains(value) {
            self
        } else {
            self.with_issue(FieldIssue::new(field, ValidationReason::NotAllowed))
        }
    }
}

impl From<String> for ValidationError {
    fn from(message: String) -> Self {
        Self {
            issues: Vec::new(),
            message: Some(message),
        }
    }
}

impl From<&str> for ValidationError {
    fn from(message: &str) -> Self {
        Self::from(message.to_string())
    }
}

impl fmt::Display for ValidationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "validation failed")?;
        if let Some(message) = &self.message {
            write!(formatter, ": {message}")?;
        }
        for (index, issue) in self.issues.iter().enumerate() {
            if index == 0 {
                formatter.write_str(": ")?;
            } else {
                formatter.write_str(", ")?;
            }
            write!(formatter, "{} {}", issue.field, issue.reason)?;
        }
        Ok(())
    }
}

impl std::error::Error for ValidationError {}
