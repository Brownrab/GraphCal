//! Numeric value model and elementary arithmetic for GraphCalc.
//!
//! The `Number` enum stores exact integers, big integers, rationals, arbitrary
//! precision decimals, and finite real approximations. Parser literals preserve
//! precision via [`NumericLiteral`].

mod contract;
mod literal;
mod optimization;
mod quadrature;
mod root_finding;

use std::fmt;
use std::str::FromStr;

use bigdecimal::{BigDecimal, RoundingMode};
use graphcalc_core::AngleMode;
use num_bigint::{BigInt, ToBigInt};
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use literal::{LiteralParseError, NumericLiteral};
pub use optimization::{
    ExtremaKind, ExtremaScanOptions, ExtremaScanResult, Extremum, OptimizationError,
    OptimizationGoal, OptimizationOptions, OptimizationResult, brent_minimize, find_all_extrema,
    golden_section_search, gradient_descent_1d, newton_minimize, try_brent_minimize,
    try_find_all_extrema, try_golden_section_search, try_gradient_descent_1d, try_newton_minimize,
};
pub use quadrature::{
    GaussLegendreOrder, QuadratureError, QuadratureOptions, QuadratureResult, adaptive_simpson,
    gauss_legendre, romberg, simpson, trapezoid, try_adaptive_simpson, try_gauss_legendre,
    try_romberg, try_simpson, try_trapezoid,
};
pub use root_finding::{
    Discontinuity, DiscontinuityKind, RootFindingError, RootFindingOptions, RootResult,
    RootScanOptions, RootScanResult, bisection, brent, find_all_roots, newton_raphson, secant,
    try_bisection, try_brent, try_find_all_roots, try_newton_raphson, try_secant,
};

const INTEGER_EPSILON: f64 = 1e-10;
const MAX_FACTORIAL: u64 = 500;
const DECIMAL_DIV_SCALE: i64 = 50;

/// A calculator number.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Number {
    /// Exact signed integer that fits in `i64`.
    Integer(i64),
    /// Exact arbitrary-precision integer.
    BigInt(BigInt),
    /// Exact reduced rational.
    Rational(BigRational),
    /// Arbitrary-precision decimal.
    Decimal(BigDecimal),
    /// Finite IEEE-754 real value.
    Real(f64),
}

impl Number {
    /// Creates an approximate real from an IEEE-754 value.
    ///
    /// Integer-valued floats stay [`Number::Real`]. Exact integers must be
    /// constructed with [`Number::from_i64`] or parsed from source text.
    pub fn from_f64(value: f64) -> Result<Self, NumericError> {
        Self::from_approximate_f64(value)
    }

    /// Creates an approximate real from an IEEE-754 value.
    ///
    /// This is the explicit conversion used by transcendental functions and
    /// numerical algorithms. It never promotes the result back to an exact
    /// integer or rational.
    pub fn from_approximate_f64(value: f64) -> Result<Self, NumericError> {
        ensure_finite(value, "number")?;
        Ok(Self::Real(normalize_zero(value)))
    }

    /// Reconstructs a number from the decimal display of an `f64`.
    ///
    /// Use this at UI boundaries where a slider or text field produced a float
    /// but the user-facing decimal should be treated as exact (`0.1` → `1/10`).
    /// Do not use this for sampled graph coordinates or numerical solvers.
    pub fn from_displayed_f64(value: f64) -> Result<Self, NumericError> {
        ensure_finite(value, "number")?;
        NumericLiteral::parse(&format!("{value}"))
            .map(|literal| literal.to_number())
            .map_err(|_| NumericError::DomainError(format!("invalid decimal `{value}`")))
    }

    /// Creates a number from an `i64`.
    #[must_use]
    pub fn from_i64(value: i64) -> Self {
        Self::Integer(value)
    }

    /// Creates a decimal number from text.
    pub fn from_decimal_str(text: &str) -> Result<Self, NumericError> {
        BigDecimal::from_str(text)
            .map(Self::Decimal)
            .map_err(|_| NumericError::DomainError(format!("invalid decimal `{text}`")))
    }

    /// Returns the value as `f64`.
    ///
    /// Exact values are converted lossily. Prefer [`Number::to_approximate_f64`]
    /// at numerical algorithm boundaries so overflow becomes an error.
    #[must_use]
    pub fn to_f64(&self) -> f64 {
        match self {
            Self::Integer(value) => *value as f64,
            Self::BigInt(value) => value.to_f64().unwrap_or(f64::INFINITY),
            Self::Rational(value) => value.to_f64().unwrap_or(f64::NAN),
            Self::Decimal(value) => value.to_f64().unwrap_or(f64::NAN),
            Self::Real(value) => *value,
        }
    }

    /// Explicit lossy conversion used by numerical methods.
    pub fn to_approximate_f64(&self) -> Result<f64, NumericError> {
        ensure_finite(self.to_f64(), "approximate conversion")
    }

    /// Explicitly converts this value into an approximate real.
    pub fn to_real(&self) -> Result<Self, NumericError> {
        match self {
            Self::Real(_) => Ok(self.clone()),
            other => Self::from_approximate_f64(other.to_approximate_f64()?),
        }
    }

    /// Returns true when the value is an exact integer or rational.
    #[must_use]
    pub fn is_exact(&self) -> bool {
        matches!(self, Self::Integer(_) | Self::BigInt(_) | Self::Rational(_))
    }

    /// Returns true when the value is an approximate IEEE-754 real.
    #[must_use]
    pub fn is_approximate(&self) -> bool {
        matches!(self, Self::Real(_))
    }

    /// Returns true when the value is finite.
    #[must_use]
    pub fn is_finite(&self) -> bool {
        match self {
            Self::Decimal(value) => value.to_f64().is_some_and(f64::is_finite),
            other => other.to_f64().is_finite(),
        }
    }

    /// Returns true when the value is exactly zero.
    #[must_use]
    pub fn is_zero(&self) -> bool {
        match self {
            Self::Integer(value) => *value == 0,
            Self::BigInt(value) => value.is_zero(),
            Self::Rational(value) => value.is_zero(),
            Self::Decimal(value) => value.is_zero(),
            Self::Real(value) => *value == 0.0,
        }
    }

    /// Returns true when the value is exactly one.
    #[must_use]
    pub fn is_one(&self) -> bool {
        match self {
            Self::Integer(value) => *value == 1,
            Self::BigInt(value) => value.is_one(),
            Self::Rational(value) => value.is_one(),
            Self::Decimal(value) => value.is_one(),
            Self::Real(value) => (*value - 1.0).abs() <= INTEGER_EPSILON,
        }
    }

    /// Returns true when the value is exactly an integer.
    #[must_use]
    pub fn is_integer(&self) -> bool {
        match self {
            Self::Integer(_) | Self::BigInt(_) => true,
            Self::Rational(value) => value.denom().is_one(),
            Self::Decimal(value) => value.fractional_digit_count() == 0,
            Self::Real(value) => is_integer(*value),
        }
    }

    /// Converts an exact value into a reduced rational.
    pub fn to_exact_rational(&self) -> Result<BigRational, NumericError> {
        match self {
            Self::Integer(value) => Ok(BigRational::from_integer((*value).into())),
            Self::BigInt(value) => Ok(BigRational::from_integer(value.clone())),
            Self::Rational(value) => Ok(value.clone()),
            Self::Decimal(value) => {
                let (bigint, scale) = value.as_bigint_and_exponent();
                let ten = BigInt::from(10u32);
                if scale >= 0 {
                    Ok(BigRational::new(bigint, ten.pow(scale as u32)).reduced())
                } else {
                    Ok(BigRational::from_integer(bigint * ten.pow((-scale) as u32)))
                }
            }
            Self::Real(_) => Err(NumericError::DomainError(
                "exact rational conversion requires an exact value".to_owned(),
            )),
        }
    }

    /// Adds two numbers.
    pub fn add_checked(&self, rhs: &Self) -> Result<Self, NumericError> {
        match (self, rhs) {
            (Self::Integer(lhs), Self::Integer(rhs)) => integer_add(*lhs, *rhs),
            (Self::Integer(lhs), Self::BigInt(rhs)) | (Self::BigInt(rhs), Self::Integer(lhs)) => {
                Ok(Self::BigInt(rhs + BigInt::from(*lhs)))
            }
            (Self::BigInt(lhs), Self::BigInt(rhs)) => Ok(Self::BigInt(lhs + rhs)),
            (Self::Rational(lhs), Self::Rational(rhs)) => Ok(Self::Rational((lhs + rhs).reduced())),
            (Self::Decimal(lhs), Self::Decimal(rhs)) => Ok(Self::Decimal(lhs + rhs)),
            _ if is_mixed_decimal(self, rhs) => {
                Ok(Self::Decimal(self.to_decimal()? + rhs.to_decimal()?))
            }
            _ if is_exact_pair(self, rhs) => {
                let lhs = self.to_exact_rational()?;
                let rhs = rhs.to_exact_rational()?;
                Ok(Self::Rational((lhs + rhs).reduced()))
            }
            _ => apply_approximate(self, rhs, "addition", |lhs, rhs| lhs + rhs),
        }
    }

    /// Subtracts two numbers.
    pub fn sub_checked(&self, rhs: &Self) -> Result<Self, NumericError> {
        match (self, rhs) {
            (Self::Integer(lhs), Self::Integer(rhs)) => integer_sub(*lhs, *rhs),
            (Self::Integer(lhs), Self::BigInt(rhs)) => Ok(Self::BigInt(BigInt::from(*lhs) - rhs)),
            (Self::BigInt(lhs), Self::Integer(rhs)) => Ok(Self::BigInt(lhs - BigInt::from(*rhs))),
            (Self::BigInt(lhs), Self::BigInt(rhs)) => Ok(Self::BigInt(lhs - rhs)),
            (Self::Rational(lhs), Self::Rational(rhs)) => Ok(Self::Rational((lhs - rhs).reduced())),
            (Self::Decimal(lhs), Self::Decimal(rhs)) => Ok(Self::Decimal(lhs - rhs)),
            _ if is_mixed_decimal(self, rhs) => {
                Ok(Self::Decimal(self.to_decimal()? - rhs.to_decimal()?))
            }
            _ if is_exact_pair(self, rhs) => {
                let lhs = self.to_exact_rational()?;
                let rhs = rhs.to_exact_rational()?;
                Ok(Self::Rational((lhs - rhs).reduced()))
            }
            _ => apply_approximate(self, rhs, "subtraction", |lhs, rhs| lhs - rhs),
        }
    }

    /// Multiplies two numbers.
    pub fn mul_checked(&self, rhs: &Self) -> Result<Self, NumericError> {
        match (self, rhs) {
            (Self::Integer(lhs), Self::Integer(rhs)) => integer_mul(*lhs, *rhs),
            (Self::Integer(lhs), Self::BigInt(rhs)) | (Self::BigInt(rhs), Self::Integer(lhs)) => {
                Ok(Self::BigInt(rhs * BigInt::from(*lhs)))
            }
            (Self::BigInt(lhs), Self::BigInt(rhs)) => Ok(Self::BigInt(lhs * rhs)),
            (Self::Rational(lhs), Self::Rational(rhs)) => Ok(Self::Rational((lhs * rhs).reduced())),
            (Self::Decimal(lhs), Self::Decimal(rhs)) => Ok(Self::Decimal(lhs * rhs)),
            _ if is_mixed_decimal(self, rhs) => {
                Ok(Self::Decimal(self.to_decimal()? * rhs.to_decimal()?))
            }
            _ if is_exact_pair(self, rhs) => {
                let lhs = self.to_exact_rational()?;
                let rhs = rhs.to_exact_rational()?;
                Ok(Self::Rational((lhs * rhs).reduced()))
            }
            _ => apply_approximate(self, rhs, "multiplication", |lhs, rhs| lhs * rhs),
        }
    }

    /// Divides two numbers.
    pub fn div_checked(&self, rhs: &Self) -> Result<Self, NumericError> {
        if rhs.is_zero() {
            return Err(NumericError::DivisionByZero);
        }

        match (self, rhs) {
            (Self::Integer(lhs), Self::Integer(rhs)) => integer_div(*lhs, *rhs),
            (Self::Integer(lhs), Self::BigInt(rhs)) => Ok(Self::Rational(
                BigRational::new(BigInt::from(*lhs), rhs.clone()).reduced(),
            )),
            (Self::BigInt(lhs), Self::Integer(rhs)) => Ok(Self::Rational(
                BigRational::new(lhs.clone(), BigInt::from(*rhs)).reduced(),
            )),
            (Self::BigInt(lhs), Self::BigInt(rhs)) => Ok(Self::Rational(
                BigRational::new(lhs.clone(), rhs.clone()).reduced(),
            )),
            (Self::Rational(lhs), Self::Rational(rhs)) => Ok(Self::Rational((lhs / rhs).reduced())),
            (Self::Decimal(lhs), Self::Decimal(rhs)) => Ok(Self::Decimal(
                lhs.with_scale_round(DECIMAL_DIV_SCALE, RoundingMode::HalfUp) / rhs,
            )),
            _ if is_mixed_decimal(self, rhs) => {
                let lhs = self.to_decimal()?;
                let rhs = rhs.to_decimal()?;
                Ok(Self::Decimal(
                    lhs.with_scale_round(DECIMAL_DIV_SCALE, RoundingMode::HalfUp) / rhs,
                ))
            }
            _ if is_exact_pair(self, rhs) => {
                let lhs = self.to_exact_rational()?;
                let rhs = rhs.to_exact_rational()?;
                Ok(Self::Rational((lhs / rhs).reduced()))
            }
            _ => apply_approximate(self, rhs, "division", |lhs, rhs| lhs / rhs),
        }
    }

    /// Computes Euclidean remainder.
    pub fn rem_checked(&self, rhs: &Self) -> Result<Self, NumericError> {
        if rhs.is_zero() {
            return Err(NumericError::DivisionByZero);
        }

        match (self, rhs) {
            (Self::Integer(lhs), Self::Integer(rhs)) => Ok(Self::Integer(lhs.rem_euclid(*rhs))),
            (Self::Integer(lhs), Self::BigInt(rhs)) => {
                Ok(Self::BigInt((BigInt::from(*lhs) % rhs).abs()))
            }
            (Self::BigInt(lhs), Self::Integer(rhs)) => {
                Ok(Self::BigInt((lhs % BigInt::from(*rhs)).abs()))
            }
            (Self::BigInt(lhs), Self::BigInt(rhs)) => Ok(Self::BigInt((lhs % rhs).abs())),
            _ if is_exact_pair(self, rhs) => {
                let lhs = self.to_exact_rational()?;
                let rhs = rhs.to_exact_rational()?;
                let quotient = (&lhs / &rhs).floor();
                Ok(Self::Rational((lhs - rhs * quotient).reduced()))
            }
            _ => apply_approximate(self, rhs, "remainder", |lhs, rhs| lhs.rem_euclid(rhs)),
        }
    }

    /// Raises this number to a power.
    pub fn pow_checked(&self, rhs: &Self) -> Result<Self, NumericError> {
        if let Some(exponent) = rhs.as_non_negative_integer() {
            return self.pow_integer(exponent);
        }

        let lhs = self.to_approximate_f64()?;
        let rhs = rhs.to_approximate_f64()?;
        let value = lhs.powf(rhs);
        if value.is_nan() {
            return Err(NumericError::DomainError(format!(
                "{lhs}^{rhs} is not real"
            )));
        }
        Self::from_approximate_f64(value)
    }

    /// Negates the value.
    pub fn neg_checked(&self) -> Result<Self, NumericError> {
        Ok(match self {
            Self::Integer(value) => Self::Integer(
                value
                    .checked_neg()
                    .ok_or(NumericError::IntegerOverflow("negation"))?,
            ),
            Self::BigInt(value) => Self::BigInt(-value),
            Self::Rational(value) => Self::Rational(-value),
            Self::Decimal(value) => Self::Decimal(-value),
            Self::Real(value) => Self::from_approximate_f64(-value)?,
        })
    }

    /// Absolute value, preserving exact integers and rationals.
    pub fn abs_checked(&self) -> Result<Self, NumericError> {
        Ok(match self {
            Self::Integer(value) => {
                if let Some(value) = value.checked_abs() {
                    Self::Integer(value)
                } else {
                    Self::BigInt(BigInt::from(*value).abs())
                }
            }
            Self::BigInt(value) => bigint_to_number(value.abs()),
            Self::Rational(value) => Self::Rational(value.abs()),
            Self::Decimal(value) => Self::Decimal(value.abs()),
            Self::Real(value) => Self::from_approximate_f64(value.abs())?,
        })
    }

    /// Floor, returning an exact integer when the result fits.
    pub fn floor_checked(&self) -> Result<Self, NumericError> {
        match self {
            Self::Integer(_) | Self::BigInt(_) => Ok(self.clone()),
            Self::Rational(value) => Ok(bigint_to_number(value.floor().to_integer())),
            Self::Decimal(value) => integer_from_f64(value.to_f64().unwrap_or(f64::NAN).floor()),
            Self::Real(value) => integer_from_f64(value.floor()),
        }
    }

    /// Ceiling, returning an exact integer when the result fits.
    pub fn ceil_checked(&self) -> Result<Self, NumericError> {
        match self {
            Self::Integer(_) | Self::BigInt(_) => Ok(self.clone()),
            Self::Rational(value) => Ok(bigint_to_number(value.ceil().to_integer())),
            Self::Decimal(value) => integer_from_f64(value.to_f64().unwrap_or(f64::NAN).ceil()),
            Self::Real(value) => integer_from_f64(value.ceil()),
        }
    }

    /// Rounding to nearest integer, returning an exact integer when the result fits.
    pub fn round_checked(&self) -> Result<Self, NumericError> {
        match self {
            Self::Integer(_) | Self::BigInt(_) => Ok(self.clone()),
            Self::Rational(value) => Ok(bigint_to_number(value.round().to_integer())),
            Self::Decimal(value) => integer_from_f64(value.to_f64().unwrap_or(f64::NAN).round()),
            Self::Real(value) => integer_from_f64(value.round()),
        }
    }

    /// Computes factorial for non-negative integers.
    pub fn factorial_checked(&self) -> Result<Self, NumericError> {
        let exponent = self
            .as_non_negative_integer()
            .ok_or(NumericError::InvalidFactorial(self.to_f64()))?;
        if exponent > MAX_FACTORIAL {
            return Err(NumericError::InvalidFactorial(exponent as f64));
        }

        let mut product = BigInt::one();
        for value in 2..=exponent {
            product *= BigInt::from(value);
        }
        Ok(bigint_to_number(product))
    }

    /// Converts to `i64` for integer-only operations.
    pub fn to_i64(&self, operation: &str) -> Result<i64, NumericError> {
        match self {
            Self::Integer(value) => Ok(*value),
            Self::BigInt(value) => value.to_i64().ok_or_else(|| {
                NumericError::DomainError(format!("{operation} requires integer arguments"))
            }),
            Self::Rational(value) if value.denom().is_one() => {
                value.numer().to_i64().ok_or_else(|| {
                    NumericError::DomainError(format!("{operation} requires integer arguments"))
                })
            }
            Self::Decimal(value) if value.fractional_digit_count() == 0 => {
                value.to_i64().ok_or_else(|| {
                    NumericError::DomainError(format!("{operation} requires integer arguments"))
                })
            }
            _ => Err(NumericError::DomainError(format!(
                "{operation} requires integer arguments"
            ))),
        }
    }

    fn to_decimal(&self) -> Result<BigDecimal, NumericError> {
        match self {
            Self::Integer(value) => Ok(BigDecimal::from(*value)),
            Self::BigInt(value) => Ok(BigDecimal::from(value.clone())),
            Self::Rational(value) => {
                let numer = BigDecimal::from(value.numer().clone());
                let denom = BigDecimal::from(value.denom().clone());
                Ok(numer.with_scale_round(DECIMAL_DIV_SCALE, RoundingMode::HalfUp) / denom)
            }
            Self::Decimal(value) => Ok(value.clone()),
            Self::Real(value) => BigDecimal::from_str(&format!("{value}"))
                .map_err(|_| NumericError::DomainError("invalid real decimal".to_owned())),
        }
    }

    fn as_non_negative_integer(&self) -> Option<u64> {
        let value = match self {
            Self::Integer(value) if *value >= 0 => BigInt::from(*value),
            Self::BigInt(value) if value >= &BigInt::zero() => value.clone(),
            Self::Rational(value) if value.denom().is_one() && value >= &BigRational::zero() => {
                value.numer().clone()
            }
            Self::Decimal(value)
                if value.fractional_digit_count() == 0 && value >= &BigDecimal::zero() =>
            {
                value.to_bigint()?
            }
            _ => return None,
        };
        value.to_u64()
    }

    fn pow_integer(&self, exponent: u64) -> Result<Self, NumericError> {
        match self {
            Self::Integer(base) if exponent <= u32::MAX as u64 => {
                let exp = exponent as u32;
                if let Some(value) = base.checked_pow(exp) {
                    return Ok(Self::Integer(value));
                }
                let base = BigInt::from(*base);
                Ok(bigint_to_number(base.pow(exp)))
            }
            Self::Integer(base) => Ok(bigint_to_number(BigInt::from(*base).pow(exponent as u32))),
            Self::BigInt(base) => Ok(bigint_to_number(base.pow(exponent as u32))),
            Self::Rational(base) => Ok(Self::Rational(base.pow(exponent as i32).reduced())),
            Self::Decimal(base) => {
                let mut result = BigDecimal::one();
                for _ in 0..exponent {
                    result *= base;
                }
                Ok(Self::Decimal(result))
            }
            Self::Real(base) => Self::from_approximate_f64(base.powf(exponent as f64)),
        }
    }
}

impl From<i64> for Number {
    fn from(value: i64) -> Self {
        Self::Integer(value)
    }
}

impl fmt::Display for Number {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&format_number(self, graphcalc_core::DisplayMode::Decimal))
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
#[must_use]
pub fn format_number(value: &Number, mode: graphcalc_core::DisplayMode) -> String {
    match mode {
        graphcalc_core::DisplayMode::Decimal => format_decimal(value),
        graphcalc_core::DisplayMode::Fraction => format_fraction(value),
    }
}

/// Returns a reserved mathematical constant.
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
pub fn unary_real(
    value: &Number,
    operation: &'static str,
    function: impl FnOnce(f64) -> f64,
) -> Result<Number, NumericError> {
    Number::from_approximate_f64(function(value.to_approximate_f64()?))
        .map_err(|error| map_non_finite_context(error, operation))
}

/// Applies a trigonometric function using the selected angle mode.
pub fn trig(
    value: &Number,
    mode: AngleMode,
    operation: &'static str,
    function: impl FnOnce(f64) -> f64,
) -> Result<Number, NumericError> {
    unary_real(
        &Number::from_approximate_f64(mode.to_radians(value.to_approximate_f64()?))?,
        operation,
        function,
    )
}

/// Applies an inverse trigonometric function and converts its output to `mode`.
pub fn inverse_trig(
    value: &Number,
    mode: AngleMode,
    operation: &'static str,
    function: impl FnOnce(f64) -> f64,
) -> Result<Number, NumericError> {
    let scalar = value.to_approximate_f64()?;
    ensure_range(operation, scalar, -1.0, 1.0)?;
    Number::from_approximate_f64(mode.from_radians(function(scalar)))
        .map_err(|error| map_non_finite_context(error, operation))
}

/// Ensures a value is positive.
pub fn ensure_positive(operation: &str, value: &Number) -> Result<(), NumericError> {
    if value.to_f64() > 0.0 {
        Ok(())
    } else {
        Err(NumericError::DomainError(format!(
            "{operation} requires x > 0"
        )))
    }
}

/// Ensures a value is non-negative.
pub fn ensure_non_negative(operation: &str, value: &Number) -> Result<(), NumericError> {
    if value.to_f64() >= 0.0 {
        Ok(())
    } else {
        Err(NumericError::DomainError(format!(
            "{operation} requires x >= 0"
        )))
    }
}

/// Ensures a value is within a closed range.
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

fn is_exact_pair(lhs: &Number, rhs: &Number) -> bool {
    !matches!(lhs, Number::Real(_) | Number::Decimal(_))
        && !matches!(rhs, Number::Real(_) | Number::Decimal(_))
}

fn both_decimal_compatible(lhs: &Number, rhs: &Number) -> bool {
    !matches!(lhs, Number::Real(_)) && !matches!(rhs, Number::Real(_))
}

fn has_decimal(lhs: &Number, rhs: &Number) -> bool {
    matches!(lhs, Number::Decimal(_)) || matches!(rhs, Number::Decimal(_))
}

fn is_mixed_decimal(lhs: &Number, rhs: &Number) -> bool {
    both_decimal_compatible(lhs, rhs) && has_decimal(lhs, rhs)
}

fn integer_add(lhs: i64, rhs: i64) -> Result<Number, NumericError> {
    lhs.checked_add(rhs)
        .map(Number::Integer)
        .ok_or(NumericError::IntegerOverflow("addition"))
        .or_else(|_| Ok(Number::BigInt(BigInt::from(lhs) + BigInt::from(rhs))))
}

fn integer_sub(lhs: i64, rhs: i64) -> Result<Number, NumericError> {
    lhs.checked_sub(rhs)
        .map(Number::Integer)
        .ok_or(NumericError::IntegerOverflow("subtraction"))
        .or_else(|_| Ok(Number::BigInt(BigInt::from(lhs) - BigInt::from(rhs))))
}

fn integer_mul(lhs: i64, rhs: i64) -> Result<Number, NumericError> {
    lhs.checked_mul(rhs)
        .map(Number::Integer)
        .ok_or(NumericError::IntegerOverflow("multiplication"))
        .or_else(|_| Ok(Number::BigInt(BigInt::from(lhs) * BigInt::from(rhs))))
}

fn integer_div(lhs: i64, rhs: i64) -> Result<Number, NumericError> {
    if rhs == 0 {
        return Err(NumericError::DivisionByZero);
    }
    if lhs % rhs == 0 {
        Ok(Number::Integer(lhs / rhs))
    } else {
        Ok(Number::Rational(
            BigRational::new(BigInt::from(lhs), BigInt::from(rhs)).reduced(),
        ))
    }
}

fn bigint_to_number(value: BigInt) -> Number {
    if let Some(value) = value.to_i64() {
        Number::Integer(value)
    } else {
        Number::BigInt(value)
    }
}

fn format_decimal(value: &Number) -> String {
    match value {
        Number::Integer(value) => value.to_string(),
        Number::BigInt(value) => value.to_string(),
        Number::Rational(value) => {
            if value.denom().is_one() {
                value.numer().to_string()
            } else if let Some(float) = value.to_f64() {
                format_decimal(&Number::Real(float))
            } else {
                format_rational(value)
            }
        }
        Number::Decimal(value) => {
            let mut text = value.normalized().to_string();
            trim_numeric_text(&mut text);
            text
        }
        Number::Real(value) => {
            let value = normalize_zero(*value);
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
    }
}

fn format_fraction(value: &Number) -> String {
    match value {
        Number::Integer(value) => value.to_string(),
        Number::BigInt(value) => value.to_string(),
        Number::Rational(value) => format_rational(value),
        Number::Decimal(value) => match Number::Decimal(value.clone()).to_exact_rational() {
            Ok(rational) => format_rational(&rational),
            Err(_) => format_decimal(&Number::Decimal(value.clone())),
        },
        Number::Real(value) => match Number::from_displayed_f64(*value) {
            Ok(Number::Real(_)) => format_decimal(&Number::Real(*value)),
            Ok(exact) => format_fraction(&exact),
            Err(_) => format_decimal(&Number::Real(*value)),
        },
    }
}

fn format_rational(value: &BigRational) -> String {
    if value.is_zero() {
        return "0".to_owned();
    }
    if value.denom().is_one() {
        return value.numer().to_string();
    }

    let reduced = value.reduced();
    let numer = reduced.numer();
    let denom = reduced.denom();
    if numer.abs() < denom.abs() {
        return format!("{numer}/{denom}");
    }

    let quotient = numer / denom;
    let remainder = numer % denom;
    if remainder.is_zero() {
        quotient.to_string()
    } else {
        format!("{quotient} {}/{denom}", remainder.abs())
    }
}

fn apply_approximate(
    lhs: &Number,
    rhs: &Number,
    operation: &'static str,
    function: impl FnOnce(f64, f64) -> f64,
) -> Result<Number, NumericError> {
    let lhs = lhs.to_approximate_f64()?;
    let rhs = rhs.to_approximate_f64()?;
    Number::from_approximate_f64(function(lhs, rhs))
        .map_err(|error| map_non_finite_context(error, operation))
}

fn integer_from_f64(value: f64) -> Result<Number, NumericError> {
    let value = ensure_finite(value, "integer conversion")?;
    if value >= i64::MIN as f64 && value <= i64::MAX as f64 {
        Ok(Number::Integer(value as i64))
    } else {
        Ok(Number::BigInt(
            BigInt::from_str(&format!("{value:.0}"))
                .map_err(|_| NumericError::DomainError("integer conversion overflow".to_owned()))?,
        ))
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
    use graphcalc_core::DisplayMode;

    #[test]
    fn preserves_exact_integer_addition() {
        assert_eq!(
            Number::Integer(2).add_checked(&Number::Integer(3)).unwrap(),
            Number::Integer(5)
        );
    }

    #[test]
    fn division_returns_exact_rational() {
        assert_eq!(
            Number::Integer(1).div_checked(&Number::Integer(2)).unwrap(),
            Number::Rational(BigRational::new_raw(1.into(), 2.into()))
        );
    }

    #[test]
    fn formats_fraction_mode() {
        let value = Number::Rational(BigRational::new_raw(3.into(), 2.into()));
        assert_eq!(format_number(&value, DisplayMode::Fraction), "1 1/2");
    }

    #[test]
    fn decimal_addition_is_exact() {
        let lhs = Number::from_decimal_str("0.1").unwrap();
        let rhs = Number::from_decimal_str("0.2").unwrap();
        let sum = lhs.add_checked(&rhs).unwrap();
        assert_eq!(sum.to_string(), "0.3");
    }

    #[test]
    fn rejects_real_domain_errors() {
        assert!(Number::Integer(-1).pow_checked(&Number::Real(0.5)).is_err());
    }

    #[test]
    fn approximate_results_stay_real() {
        let value = unary_real(&Number::Integer(0), "sin", f64::sin).unwrap();
        assert!(matches!(value, Number::Real(_)));
    }
}
