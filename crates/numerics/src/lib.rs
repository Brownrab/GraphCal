//! Numeric value model and elementary arithmetic for GraphCalc.
//!
//! The current implementation stores exact small integers and finite real
//! values. The enum boundary is deliberate: future BigInt, rational, decimal,
//! complex, and interval variants can be added here without teaching parser,
//! graphing, or GUI code how numeric storage works.

use std::fmt;

use graphcalc_core::AngleMode;
use serde::{Deserialize, Serialize};
use thiserror::Error;

const INTEGER_EPSILON: f64 = 1e-10;
const MAX_FACTORIAL: u64 = 170;

/// A calculator number.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Number {
    /// Exact signed integer that fits in `i64`.
    Integer(i64),
    /// Finite IEEE-754 real value.
    Real(f64),
}

impl Number {
    /// Creates a number from an `f64`, preserving exact small integers.
    ///
    /// # Errors
    ///
    /// Returns an error when the value is NaN or infinite.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_numerics::Number;
    ///
    /// assert_eq!(Number::from_f64(2.0).unwrap(), Number::Integer(2));
    /// ```
    pub fn from_f64(value: f64) -> Result<Self, NumericError> {
        ensure_finite(value, "number")?;
        if value.fract() == 0.0 && value >= i64::MIN as f64 && value <= i64::MAX as f64 {
            Ok(Self::Integer(value as i64))
        } else {
            Ok(Self::Real(normalize_zero(value)))
        }
    }

    /// Returns the value as `f64`.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_numerics::Number;
    ///
    /// assert_eq!(Number::Integer(3).to_f64(), 3.0);
    /// ```
    #[must_use]
    pub fn to_f64(self) -> f64 {
        match self {
            Self::Integer(value) => value as f64,
            Self::Real(value) => value,
        }
    }

    /// Returns true when the value is finite.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_numerics::Number;
    ///
    /// assert!(Number::Integer(1).is_finite());
    /// ```
    #[must_use]
    pub fn is_finite(self) -> bool {
        self.to_f64().is_finite()
    }

    /// Adds two numbers.
    ///
    /// # Errors
    ///
    /// Returns an error on non-finite results.
    pub fn add_checked(self, rhs: Self) -> Result<Self, NumericError> {
        match (self, rhs) {
            (Self::Integer(lhs), Self::Integer(rhs)) => lhs
                .checked_add(rhs)
                .map(Self::Integer)
                .ok_or(NumericError::IntegerOverflow("addition")),
            _ => Self::from_f64(self.to_f64() + rhs.to_f64()),
        }
    }

    /// Subtracts two numbers.
    ///
    /// # Errors
    ///
    /// Returns an error on non-finite results.
    pub fn sub_checked(self, rhs: Self) -> Result<Self, NumericError> {
        match (self, rhs) {
            (Self::Integer(lhs), Self::Integer(rhs)) => lhs
                .checked_sub(rhs)
                .map(Self::Integer)
                .ok_or(NumericError::IntegerOverflow("subtraction")),
            _ => Self::from_f64(self.to_f64() - rhs.to_f64()),
        }
    }

    /// Multiplies two numbers.
    ///
    /// # Errors
    ///
    /// Returns an error on non-finite results.
    pub fn mul_checked(self, rhs: Self) -> Result<Self, NumericError> {
        match (self, rhs) {
            (Self::Integer(lhs), Self::Integer(rhs)) => lhs
                .checked_mul(rhs)
                .map(Self::Integer)
                .ok_or(NumericError::IntegerOverflow("multiplication")),
            _ => Self::from_f64(self.to_f64() * rhs.to_f64()),
        }
    }

    /// Divides two numbers.
    ///
    /// # Errors
    ///
    /// Returns an error on division by zero or non-finite results.
    pub fn div_checked(self, rhs: Self) -> Result<Self, NumericError> {
        if rhs.to_f64() == 0.0 {
            return Err(NumericError::DivisionByZero);
        }

        if let (Self::Integer(lhs), Self::Integer(rhs)) = (self, rhs)
            && lhs % rhs == 0
        {
            return Ok(Self::Integer(lhs / rhs));
        }

        Self::from_f64(self.to_f64() / rhs.to_f64())
    }

    /// Computes Euclidean remainder.
    ///
    /// # Errors
    ///
    /// Returns an error on division by zero or non-finite results.
    pub fn rem_checked(self, rhs: Self) -> Result<Self, NumericError> {
        if rhs.to_f64() == 0.0 {
            return Err(NumericError::DivisionByZero);
        }

        match (self, rhs) {
            (Self::Integer(lhs), Self::Integer(rhs)) => Ok(Self::Integer(lhs.rem_euclid(rhs))),
            _ => Self::from_f64(self.to_f64().rem_euclid(rhs.to_f64())),
        }
    }

    /// Raises this number to a power.
    ///
    /// # Errors
    ///
    /// Returns an error when the real-valued result is undefined or non-finite.
    pub fn pow_checked(self, rhs: Self) -> Result<Self, NumericError> {
        if let (Self::Integer(base), Self::Integer(exponent)) = (self, rhs)
            && exponent >= 0
            && let Ok(exponent) = u32::try_from(exponent)
            && let Some(value) = base.checked_pow(exponent)
        {
            return Ok(Self::Integer(value));
        }

        let lhs = self.to_f64();
        let rhs = rhs.to_f64();
        let value = lhs.powf(rhs);
        if value.is_nan() {
            return Err(NumericError::DomainError(format!(
                "{lhs}^{rhs} is not real"
            )));
        }
        Self::from_f64(value)
    }

    /// Negates the value.
    ///
    /// # Errors
    ///
    /// Returns an error on integer overflow.
    pub fn neg_checked(self) -> Result<Self, NumericError> {
        match self {
            Self::Integer(value) => value
                .checked_neg()
                .map(Self::Integer)
                .ok_or(NumericError::IntegerOverflow("negation")),
            Self::Real(value) => Self::from_f64(-value),
        }
    }

    /// Computes factorial for non-negative integers.
    ///
    /// # Errors
    ///
    /// Returns an error when the value is not an integer in the supported range.
    pub fn factorial_checked(self) -> Result<Self, NumericError> {
        let value = self.to_f64();
        if !is_integer(value) || value < 0.0 || value > MAX_FACTORIAL as f64 {
            return Err(NumericError::InvalidFactorial(value));
        }

        let n = value.round() as u64;
        Self::from_f64((1..=n).fold(1.0, |acc, value| acc * value as f64))
    }

    /// Converts to `i64` for integer-only operations.
    ///
    /// # Errors
    ///
    /// Returns an error when the value is not an integer in range.
    pub fn to_i64(self, operation: &str) -> Result<i64, NumericError> {
        let value = self.to_f64();
        if !is_integer(value) || value < i64::MIN as f64 + 1.0 || value > i64::MAX as f64 {
            return Err(NumericError::DomainError(format!(
                "{operation} requires integer arguments"
            )));
        }
        Ok(value.round() as i64)
    }
}

impl From<i64> for Number {
    fn from(value: i64) -> Self {
        Self::Integer(value)
    }
}

impl fmt::Display for Number {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&format_number(*self))
    }
}

/// Error returned by numeric operations.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum NumericError {
    /// Division or remainder by zero.
    #[error("division by zero")]
    DivisionByZero,
    /// A value is outside the supported real-valued domain.
    #[error("domain error: {0}")]
    DomainError(String),
    /// Factorial input is invalid.
    #[error("factorial requires an integer from 0 to {MAX_FACTORIAL}, found {0}")]
    InvalidFactorial(f64),
    /// A numeric operation overflowed an exact integer.
    #[error("integer overflow during {0}")]
    IntegerOverflow(&'static str),
    /// A numeric operation overflowed to infinity or NaN.
    #[error("non-finite numeric result in {0}")]
    NonFiniteResult(String),
}

/// Formats a finite calculator number for display.
///
/// # Examples
///
/// ```
/// use graphcalc_numerics::{format_number, Number};
///
/// assert_eq!(format_number(Number::Integer(2)), "2");
/// ```
#[must_use]
pub fn format_number(value: Number) -> String {
    let value = normalize_zero(value.to_f64());
    if !value.is_finite() {
        return value.to_string();
    }

    let abs = value.abs();
    let mut text = if abs != 0.0 && !(1e-6..1e12).contains(&abs) {
        format!("{value:.12e}")
    } else {
        format!("{value:.12}")
    };
    trim_numeric_text(&mut text);
    text
}

/// Returns a reserved mathematical constant.
///
/// # Examples
///
/// ```
/// use graphcalc_numerics::{constant_value, Number};
///
/// assert_eq!(constant_value("tau").unwrap().to_f64(), std::f64::consts::TAU);
/// assert_eq!(constant_value("unknown"), None);
/// ```
#[must_use]
pub fn constant_value(name: &str) -> Option<Number> {
    match name {
        "pi" | "π" => Some(Number::Real(std::f64::consts::PI)),
        "e" => Some(Number::Real(std::f64::consts::E)),
        "tau" | "τ" => Some(Number::Real(std::f64::consts::TAU)),
        "phi" | "φ" => Some(Number::Real(1.618_033_988_749_895)),
        _ => None,
    }
}

/// Returns true when `name` is a reserved mathematical constant.
#[must_use]
pub fn is_reserved_constant(name: &str) -> bool {
    constant_value(name).is_some()
}

/// Applies a unary real function.
///
/// # Errors
///
/// Returns an error when the result is not finite.
pub fn unary_real(
    value: Number,
    operation: &'static str,
    function: impl FnOnce(f64) -> f64,
) -> Result<Number, NumericError> {
    Number::from_f64(function(value.to_f64()))
        .map_err(|error| map_non_finite_context(error, operation))
}

/// Applies a trigonometric function using the selected angle mode.
///
/// # Errors
///
/// Returns an error when the result is not finite.
pub fn trig(
    value: Number,
    mode: AngleMode,
    operation: &'static str,
    function: impl FnOnce(f64) -> f64,
) -> Result<Number, NumericError> {
    unary_real(
        Number::Real(mode.to_radians(value.to_f64())),
        operation,
        function,
    )
}

/// Applies an inverse trigonometric function and converts its output to `mode`.
///
/// # Errors
///
/// Returns an error when input is outside `[-1, 1]` or the result is not finite.
pub fn inverse_trig(
    value: Number,
    mode: AngleMode,
    operation: &'static str,
    function: impl FnOnce(f64) -> f64,
) -> Result<Number, NumericError> {
    let value = value.to_f64();
    ensure_range(operation, value, -1.0, 1.0)?;
    Number::from_f64(mode.from_radians(function(value)))
        .map_err(|error| map_non_finite_context(error, operation))
}

/// Ensures a value is positive.
///
/// # Errors
///
/// Returns an error when `value <= 0`.
pub fn ensure_positive(operation: &str, value: Number) -> Result<(), NumericError> {
    if value.to_f64() > 0.0 {
        Ok(())
    } else {
        Err(NumericError::DomainError(format!(
            "{operation} requires x > 0"
        )))
    }
}

/// Ensures a value is non-negative.
///
/// # Errors
///
/// Returns an error when `value < 0`.
pub fn ensure_non_negative(operation: &str, value: Number) -> Result<(), NumericError> {
    if value.to_f64() >= 0.0 {
        Ok(())
    } else {
        Err(NumericError::DomainError(format!(
            "{operation} requires x >= 0"
        )))
    }
}

/// Ensures a value is within a closed range.
///
/// # Errors
///
/// Returns an error when `value` is outside `min..=max`.
pub fn ensure_range(operation: &str, value: f64, min: f64, max: f64) -> Result<(), NumericError> {
    if (min..=max).contains(&value) {
        Ok(())
    } else {
        Err(NumericError::DomainError(format!(
            "{operation} requires {min} <= x <= {max}"
        )))
    }
}

/// Greatest common divisor.
#[must_use]
pub fn gcd_i64(lhs: i64, rhs: i64) -> i64 {
    let mut a = lhs.abs();
    let mut b = rhs.abs();
    while b != 0 {
        let next = a % b;
        a = b;
        b = next;
    }
    a
}

/// Least common multiple.
#[must_use]
pub fn lcm_i64(lhs: i64, rhs: i64) -> i64 {
    if lhs == 0 || rhs == 0 {
        0
    } else {
        (lhs / gcd_i64(lhs, rhs) * rhs).abs()
    }
}

fn ensure_finite(value: f64, context: &str) -> Result<f64, NumericError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(NumericError::NonFiniteResult(context.to_owned()))
    }
}

fn map_non_finite_context(error: NumericError, operation: &'static str) -> NumericError {
    match error {
        NumericError::NonFiniteResult(_) => NumericError::NonFiniteResult(operation.to_owned()),
        error => error,
    }
}

fn normalize_zero(value: f64) -> f64 {
    if value == -0.0 { 0.0 } else { value }
}

fn trim_numeric_text(text: &mut String) {
    if let Some(exponent_index) = text.find('e') {
        let mut mantissa = text[..exponent_index].to_owned();
        trim_numeric_text(&mut mantissa);
        let exponent = text[exponent_index..].to_owned();
        *text = format!("{mantissa}{exponent}");
        return;
    }

    if text.contains('.') {
        while text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
    }
}

fn is_integer(value: f64) -> bool {
    value.is_finite() && (value - value.round()).abs() <= INTEGER_EPSILON
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_exact_integer_addition() {
        assert_eq!(
            Number::Integer(2).add_checked(Number::Integer(3)).unwrap(),
            Number::Integer(5)
        );
    }

    #[test]
    fn division_promotes_to_real_when_needed() {
        assert_eq!(
            Number::Integer(1).div_checked(Number::Integer(2)).unwrap(),
            Number::Real(0.5)
        );
    }

    #[test]
    fn rejects_real_domain_errors() {
        assert!(Number::Integer(-1).pow_checked(Number::Real(0.5)).is_err());
    }
}
