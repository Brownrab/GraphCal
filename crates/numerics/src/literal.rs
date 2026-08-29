//! Exact numeric literals parsed from source text.

use std::str::FromStr;

use bigdecimal::BigDecimal;
use num_bigint::BigInt;
use num_rational::BigRational;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::Number;

/// A numeric literal preserving the precision of source text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum NumericLiteral {
    /// Exact signed integer that fits in `i64`.
    Integer(i64),
    /// Exact arbitrary-precision integer.
    BigInt(BigInt),
    /// Exact reduced rational (includes finite decimals).
    Rational(BigRational),
    /// Arbitrary-precision decimal (scientific and high-precision forms).
    Decimal(BigDecimal),
    /// Approximate real from values that cannot be represented exactly.
    Real(f64),
}

/// Error returned when a numeric literal cannot be parsed.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum LiteralParseError {
    /// The literal text is empty.
    #[error("empty numeric literal")]
    Empty,
    /// The literal is not a valid number.
    #[error("invalid numeric literal `{0}`")]
    Invalid(String),
    /// The literal is not finite.
    #[error("non-finite numeric literal `{0}`")]
    NonFinite(String),
}

impl NumericLiteral {
    /// Parses a numeric literal from lexer text.
    ///
    /// # Errors
    ///
    /// Returns an error when the text is empty or not a finite number.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_numerics::NumericLiteral;
    ///
    /// assert_eq!(NumericLiteral::parse("42").unwrap(), NumericLiteral::Integer(42));
    /// ```
    pub fn parse(text: &str) -> Result<Self, LiteralParseError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(LiteralParseError::Empty);
        }

        let is_big_decimal = text.ends_with('m') || text.ends_with('M');
        let text = text.trim_end_matches(['m', 'M']);

        if is_big_decimal {
            return BigDecimal::from_str(text)
                .map(NumericLiteral::Decimal)
                .map_err(|_| LiteralParseError::Invalid(text.to_owned()));
        }

        if text.contains(['e', 'E']) {
            return parse_scientific(text);
        }

        if text.contains('/') {
            return parse_fraction(text);
        }

        if text.contains('.') {
            return parse_decimal(text);
        }

        parse_integer(text)
    }

    /// Converts the literal into a runtime calculator number.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_numerics::{Number, NumericLiteral};
    /// use num_rational::BigRational;
    ///
    /// let literal = NumericLiteral::parse("0.5").unwrap();
    /// assert_eq!(
    ///     literal.to_number(),
    ///     Number::Rational(BigRational::new_raw(1.into(), 2.into()))
    /// );
    /// ```
    #[must_use]
    pub fn to_number(&self) -> Number {
        match self {
            Self::Integer(value) => Number::Integer(*value),
            Self::BigInt(value) => Number::BigInt(value.clone()),
            Self::Rational(value) => Number::Rational(value.clone()),
            Self::Decimal(value) => Number::Decimal(value.clone()),
            Self::Real(value) => Number::from_f64(*value).unwrap_or(Number::Real(*value)),
        }
    }
}

fn parse_integer(text: &str) -> Result<NumericLiteral, LiteralParseError> {
    if let Ok(value) = text.parse::<i64>() {
        return Ok(NumericLiteral::Integer(value));
    }

    let value = BigInt::from_str(text).map_err(|_| LiteralParseError::Invalid(text.to_owned()))?;
    Ok(NumericLiteral::BigInt(value))
}

fn parse_fraction(text: &str) -> Result<NumericLiteral, LiteralParseError> {
    let (num_str, den_str) = text
        .split_once('/')
        .ok_or_else(|| LiteralParseError::Invalid(text.to_owned()))?;
    let num = BigInt::from_str(num_str).map_err(|_| LiteralParseError::Invalid(text.to_owned()))?;
    let den = BigInt::from_str(den_str).map_err(|_| LiteralParseError::Invalid(text.to_owned()))?;

    if den == BigInt::from(0u32) {
        return Err(LiteralParseError::Invalid(text.to_owned()));
    }

    let rational = BigRational::new(num, den).reduced();
    Ok(NumericLiteral::Rational(rational))
}

fn parse_decimal(text: &str) -> Result<NumericLiteral, LiteralParseError> {
    let negative = text.starts_with('-');
    let unsigned = text.trim_start_matches('-');
    let (whole, fraction) = unsigned
        .split_once('.')
        .ok_or_else(|| LiteralParseError::Invalid(text.to_owned()))?;

    if whole.is_empty() && fraction.is_empty() {
        return Err(LiteralParseError::Invalid(text.to_owned()));
    }
    if !whole.chars().all(|ch| ch.is_ascii_digit())
        || !fraction.chars().all(|ch| ch.is_ascii_digit())
    {
        return Err(LiteralParseError::Invalid(text.to_owned()));
    }

    let scale = fraction.len();
    let digits = format!("{whole}{fraction}");
    let mut numerator =
        BigInt::from_str(&digits).map_err(|_| LiteralParseError::Invalid(text.to_owned()))?;
    if negative {
        numerator = -numerator;
    }

    let denominator = BigInt::from(10u64).pow(scale as u32);
    let rational = BigRational::new(numerator, denominator).reduced();
    Ok(NumericLiteral::Rational(rational))
}

fn parse_scientific(text: &str) -> Result<NumericLiteral, LiteralParseError> {
    if let Some(rational) = rational_from_scientific(text) {
        return Ok(NumericLiteral::Rational(rational));
    }

    if let Ok(decimal) = BigDecimal::from_str(text) {
        return Ok(NumericLiteral::Decimal(decimal));
    }

    let value = text
        .parse::<f64>()
        .map_err(|_| LiteralParseError::Invalid(text.to_owned()))?;
    if !value.is_finite() {
        return Err(LiteralParseError::NonFinite(text.to_owned()));
    }
    Ok(NumericLiteral::Real(value))
}

fn rational_from_scientific(text: &str) -> Option<BigRational> {
    let (mantissa_text, exponent_text) = split_scientific(text)?;
    let exponent: i64 = exponent_text.parse().ok()?;
    let mantissa = if mantissa_text.contains('.') {
        parse_decimal(&mantissa_text).ok()?
    } else {
        parse_integer(&mantissa_text).ok()?
    };
    let mantissa_rational = match mantissa {
        NumericLiteral::Rational(value) => value,
        NumericLiteral::Integer(value) => BigRational::from_integer(value.into()),
        NumericLiteral::BigInt(value) => BigRational::from_integer(value),
        NumericLiteral::Decimal(_) | NumericLiteral::Real(_) => return None,
    };

    let scale = BigInt::from(10u64).pow(exponent.unsigned_abs() as u32);
    let scaled = if exponent >= 0 {
        mantissa_rational * BigRational::from_integer(scale)
    } else {
        mantissa_rational / BigRational::from_integer(scale)
    };
    Some(scaled.reduced())
}

fn split_scientific(text: &str) -> Option<(String, String)> {
    let index = text.find(['e', 'E'])?;
    let (mantissa, rest) = text.split_at(index);
    let exponent = rest[1..].trim_start_matches('+').to_owned();
    if exponent.is_empty() || !exponent.chars().all(|ch| ch.is_ascii_digit() || ch == '-') {
        return None;
    }
    if exponent.matches('-').count() > 1 || exponent.starts_with("--") {
        return None;
    }
    Some((mantissa.to_owned(), exponent))
}

#[cfg(test)]
mod tests {
    use super::*;
    use num_traits::ToPrimitive;

    #[test]
    fn parses_large_integer_as_bigint() {
        let literal = NumericLiteral::parse("99999999999999999999").unwrap();
        assert!(matches!(literal, NumericLiteral::BigInt(_)));
    }

    #[test]
    fn parses_decimal_exactly() {
        let literal = NumericLiteral::parse("0.1").unwrap();
        let Number::Rational(rational) = literal.to_number() else {
            panic!("expected rational");
        };
        assert_eq!(rational.to_f64().unwrap(), 0.1);
    }

    #[test]
    fn parses_scientific_exactly_when_possible() {
        let literal = NumericLiteral::parse("1.25e-3").unwrap();
        let Number::Rational(rational) = literal.to_number() else {
            panic!("expected rational");
        };
        assert_eq!(rational.to_f64().unwrap(), 0.00125);
    }

    #[test]
    fn parses_fraction_literal() {
        let literal = NumericLiteral::parse("1/3").unwrap();
        let NumericLiteral::Rational(rational) = &literal else {
            panic!("expected rational, got {literal:?}");
        };
        assert_eq!(*rational.numer(), 1.into());
        assert_eq!(*rational.denom(), 3.into());

        // Reduction check
        let literal_reduced = NumericLiteral::parse("2/4").unwrap();
        let NumericLiteral::Rational(rational_red) = &literal_reduced else {
            panic!("expected rational");
        };
        assert_eq!(*rational_red.numer(), 1.into());
        assert_eq!(*rational_red.denom(), 2.into());

        // Divide by zero check
        assert!(NumericLiteral::parse("1/0").is_err());
    }

    #[test]
    fn parses_bigdecimal_suffix() {
        let literal = NumericLiteral::parse("12.345678901234567890m").unwrap();
        let NumericLiteral::Decimal(decimal) = &literal else {
            panic!("expected decimal, got {literal:?}");
        };
        assert_eq!(decimal.to_string(), "12.345678901234567890");
    }
}
