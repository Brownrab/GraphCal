//! Scalar abstraction for linear algebra elements.
//!
//! Provides a unified interface supporting exact representations (`Number`, `BigRational`)
//! and approximate floating-point calculations (`f64`).

use std::fmt;

use graphcalc_numerics::Number;
use num_rational::BigRational;
use num_traits::{One, ToPrimitive, Zero};
use serde::{Serialize, de::DeserializeOwned};

use crate::error::LinearAlgebraError;

/// Core scalar trait for matrix and vector elements.
pub trait Scalar:
    Clone + PartialEq + fmt::Debug + fmt::Display + Serialize + DeserializeOwned + 'static
{
    /// The additive identity (0).
    fn zero() -> Self;

    /// The multiplicative identity (1).
    fn one() -> Self;

    /// Returns `true` if this scalar is zero.
    fn is_zero(&self) -> bool;

    /// Returns `true` if this scalar is one.
    fn is_one(&self) -> bool;

    /// Adds two scalars.
    fn add(&self, other: &Self) -> Result<Self, LinearAlgebraError>;

    /// Subtracts two scalars.
    fn sub(&self, other: &Self) -> Result<Self, LinearAlgebraError>;

    /// Multiplies two scalars.
    fn mul(&self, other: &Self) -> Result<Self, LinearAlgebraError>;

    /// Divides two scalars.
    fn div(&self, other: &Self) -> Result<Self, LinearAlgebraError>;

    /// Negates this scalar.
    fn neg(&self) -> Result<Self, LinearAlgebraError>;

    /// Returns the absolute value as an `f64` (used for partial pivoting selection).
    fn abs_f64(&self) -> f64;

    /// Converts an `i64` integer into this scalar.
    fn from_i64(val: i64) -> Self;

    /// Converts an `f64` into this scalar.
    fn from_f64(val: f64) -> Result<Self, LinearAlgebraError>;

    /// Lossy conversion to `f64` for display/graphing.
    fn to_f64(&self) -> f64;

    /// Multiplies and adds: `(self * mul) + add`.
    fn mul_add(&self, mul: &Self, add: &Self) -> Result<Self, LinearAlgebraError> {
        let prod = self.mul(mul)?;
        prod.add(add)
    }
}

fn simplify_number(n: Number) -> Number {
    match n {
        Number::Rational(r) if r.denom().is_one() => {
            let numer = r.into_raw().0;
            if let Some(val) = numer.to_i64() {
                Number::Integer(val)
            } else {
                Number::BigInt(numer)
            }
        }
        Number::BigInt(b) => {
            if let Some(val) = b.to_i64() {
                Number::Integer(val)
            } else {
                Number::BigInt(b)
            }
        }
        other => other,
    }
}

impl Scalar for Number {
    fn zero() -> Self {
        Self::Integer(0)
    }

    fn one() -> Self {
        Self::Integer(1)
    }

    fn is_zero(&self) -> bool {
        Number::is_zero(self)
    }

    fn is_one(&self) -> bool {
        Number::is_one(self)
    }

    fn add(&self, other: &Self) -> Result<Self, LinearAlgebraError> {
        self.add_checked(other)
            .map(simplify_number)
            .map_err(Into::into)
    }

    fn sub(&self, other: &Self) -> Result<Self, LinearAlgebraError> {
        self.sub_checked(other)
            .map(simplify_number)
            .map_err(Into::into)
    }

    fn mul(&self, other: &Self) -> Result<Self, LinearAlgebraError> {
        self.mul_checked(other)
            .map(simplify_number)
            .map_err(Into::into)
    }

    fn div(&self, other: &Self) -> Result<Self, LinearAlgebraError> {
        if Number::is_zero(other) {
            Err(LinearAlgebraError::Numeric("division by zero".to_owned()))
        } else {
            self.div_checked(other)
                .map(simplify_number)
                .map_err(Into::into)
        }
    }

    fn neg(&self) -> Result<Self, LinearAlgebraError> {
        self.neg_checked().map(simplify_number).map_err(Into::into)
    }

    fn abs_f64(&self) -> f64 {
        self.to_f64().abs()
    }

    fn from_i64(val: i64) -> Self {
        Self::Integer(val)
    }

    fn from_f64(val: f64) -> Result<Self, LinearAlgebraError> {
        Self::from_approximate_f64(val).map_err(Into::into)
    }

    fn to_f64(&self) -> f64 {
        Number::to_f64(self)
    }
}

const F64_EPSILON: f64 = 1e-12;

impl Scalar for f64 {
    fn zero() -> Self {
        0.0
    }

    fn one() -> Self {
        1.0
    }

    fn is_zero(&self) -> bool {
        self.abs() <= F64_EPSILON
    }

    fn is_one(&self) -> bool {
        (*self - 1.0).abs() <= F64_EPSILON
    }

    fn add(&self, other: &Self) -> Result<Self, LinearAlgebraError> {
        let res = self + other;
        if res.is_finite() {
            Ok(res)
        } else {
            Err(LinearAlgebraError::Numeric(
                "non-finite result in addition".to_owned(),
            ))
        }
    }

    fn sub(&self, other: &Self) -> Result<Self, LinearAlgebraError> {
        let res = self - other;
        if res.is_finite() {
            Ok(res)
        } else {
            Err(LinearAlgebraError::Numeric(
                "non-finite result in subtraction".to_owned(),
            ))
        }
    }

    fn mul(&self, other: &Self) -> Result<Self, LinearAlgebraError> {
        let res = self * other;
        if res.is_finite() {
            Ok(res)
        } else {
            Err(LinearAlgebraError::Numeric(
                "non-finite result in multiplication".to_owned(),
            ))
        }
    }

    fn div(&self, other: &Self) -> Result<Self, LinearAlgebraError> {
        if other.abs() <= F64_EPSILON {
            Err(LinearAlgebraError::Numeric("division by zero".to_owned()))
        } else {
            let res = self / other;
            if res.is_finite() {
                Ok(res)
            } else {
                Err(LinearAlgebraError::Numeric(
                    "non-finite result in division".to_owned(),
                ))
            }
        }
    }

    fn neg(&self) -> Result<Self, LinearAlgebraError> {
        Ok(-(*self))
    }

    fn abs_f64(&self) -> f64 {
        self.abs()
    }

    fn from_i64(val: i64) -> Self {
        val as f64
    }

    fn from_f64(val: f64) -> Result<Self, LinearAlgebraError> {
        if val.is_finite() {
            Ok(val)
        } else {
            Err(LinearAlgebraError::Numeric("non-finite f64".to_owned()))
        }
    }

    fn to_f64(&self) -> f64 {
        *self
    }
}

impl Scalar for BigRational {
    fn zero() -> Self {
        <Self as Zero>::zero()
    }

    fn one() -> Self {
        <Self as One>::one()
    }

    fn is_zero(&self) -> bool {
        <Self as Zero>::is_zero(self)
    }

    fn is_one(&self) -> bool {
        <Self as One>::is_one(self)
    }

    fn add(&self, other: &Self) -> Result<Self, LinearAlgebraError> {
        Ok((self + other).reduced())
    }

    fn sub(&self, other: &Self) -> Result<Self, LinearAlgebraError> {
        Ok((self - other).reduced())
    }

    fn mul(&self, other: &Self) -> Result<Self, LinearAlgebraError> {
        Ok((self * other).reduced())
    }

    fn div(&self, other: &Self) -> Result<Self, LinearAlgebraError> {
        if num_traits::Zero::is_zero(other) {
            Err(LinearAlgebraError::Numeric("division by zero".to_owned()))
        } else {
            Ok((self / other).reduced())
        }
    }

    fn neg(&self) -> Result<Self, LinearAlgebraError> {
        Ok(-self.clone())
    }

    fn abs_f64(&self) -> f64 {
        num_traits::ToPrimitive::to_f64(self).unwrap_or(0.0).abs()
    }

    fn from_i64(val: i64) -> Self {
        Self::from_integer(val.into())
    }

    fn from_f64(val: f64) -> Result<Self, LinearAlgebraError> {
        Self::from_float(val).ok_or_else(|| {
            LinearAlgebraError::Numeric(format!("cannot convert `{val}` to rational"))
        })
    }

    fn to_f64(&self) -> f64 {
        num_traits::ToPrimitive::to_f64(self).unwrap_or(0.0)
    }
}
