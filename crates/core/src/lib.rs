//! Shared domain types that are below parsing, evaluation, CAS, graphing, and UI.
//!
//! This crate is intentionally small. It should contain stable cross-cutting
//! contracts, not implementation-heavy math logic.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Calculator angle mode for trigonometric functions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AngleMode {
    /// Radians.
    Radian,
    /// Degrees.
    Degree,
    /// Gradians.
    Gradian,
}

impl Default for AngleMode {
    fn default() -> Self {
        Self::Radian
    }
}

/// Calculator display mode for numeric results.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DisplayMode {
    /// Decimal (or scientific) notation.
    Decimal,
    /// Reduced fraction when the value is exactly rational.
    Fraction,
}

impl Default for DisplayMode {
    fn default() -> Self {
        Self::Decimal
    }
}

impl AngleMode {
    /// Converts a value in this angle mode to radians.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_core::AngleMode;
    ///
    /// assert!((AngleMode::Degree.to_radians(180.0) - std::f64::consts::PI).abs() < 1e-12);
    /// ```
    #[must_use]
    pub fn to_radians(self, value: f64) -> f64 {
        match self {
            Self::Radian => value,
            Self::Degree => value.to_radians(),
            Self::Gradian => value * std::f64::consts::PI / 200.0,
        }
    }

    /// Converts a radian value into this angle mode.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_core::AngleMode;
    ///
    /// assert!((AngleMode::Gradian.from_radians(std::f64::consts::PI) - 200.0).abs() < 1e-12);
    /// ```
    #[must_use]
    pub fn from_radians(self, value: f64) -> f64 {
        match self {
            Self::Radian => value,
            Self::Degree => value.to_degrees(),
            Self::Gradian => value * 200.0 / std::f64::consts::PI,
        }
    }
}

/// Error returned when a user-facing identifier is invalid.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum IdentifierError {
    /// The identifier is empty.
    #[error("identifier cannot be empty")]
    Empty,
    /// The first character cannot start an identifier.
    #[error("identifier `{name}` starts with invalid character `{ch}`")]
    InvalidStart {
        /// Invalid identifier.
        name: String,
        /// Invalid character.
        ch: char,
    },
    /// A later character cannot appear in an identifier.
    #[error("identifier `{name}` contains invalid character `{ch}`")]
    InvalidCharacter {
        /// Invalid identifier.
        name: String,
        /// Invalid character.
        ch: char,
    },
}

/// Validates a GraphCalc identifier.
///
/// # Errors
///
/// Returns an error when `name` is empty or contains characters that cannot be
/// represented by the expression lexer.
///
/// # Examples
///
/// ```
/// use graphcalc_core::validate_identifier;
///
/// assert!(validate_identifier("theta_1").is_ok());
/// assert!(validate_identifier("1x").is_err());
/// ```
pub fn validate_identifier(name: &str) -> Result<(), IdentifierError> {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return Err(IdentifierError::Empty);
    };
    if !is_identifier_start(first) {
        return Err(IdentifierError::InvalidStart {
            name: name.to_owned(),
            ch: first,
        });
    }

    for ch in chars {
        if !is_identifier_continue(ch) {
            return Err(IdentifierError::InvalidCharacter {
                name: name.to_owned(),
                ch,
            });
        }
    }

    Ok(())
}

fn is_identifier_start(ch: char) -> bool {
    ch == '_' || ch.is_alphabetic()
}

fn is_identifier_continue(ch: char) -> bool {
    ch == '_' || ch.is_alphanumeric()
}
