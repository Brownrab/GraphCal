//! Exact versus approximate numeric contract.
//!
//! - [`Number::Integer`], [`Number::BigInt`], and [`Number::Rational`] are exact.
//! - [`Number::Decimal`] uses exact decimal arithmetic until mixed with a real.
//! - [`Number::Real`] is approximate IEEE-754. Transcendental functions and mixed
//!   exact/real arithmetic convert through [`Number::to_approximate_f64`].
//! - Formatting uses [`graphcalc_core::DisplayMode`] and never changes stored values.

#[cfg(test)]
mod tests {
    use crate::{Number, NumericLiteral};
    use num_rational::BigRational;
    use proptest::prelude::*;

    #[test]
    fn approximate_construction_does_not_canonicalize_integers() {
        let value = Number::from_approximate_f64(2.0).unwrap();
        assert!(value.is_approximate());
        assert!(!value.is_exact());
    }

    #[test]
    fn displayed_float_recovers_exact_tenth() {
        let value = Number::from_displayed_f64(0.1).unwrap();
        assert_eq!(
            value,
            Number::Rational(BigRational::new(1.into(), 10.into()))
        );
    }

    #[test]
    fn mixed_real_arithmetic_stays_approximate() {
        let sum = Number::Integer(1)
            .add_checked(&Number::from_approximate_f64(0.5).unwrap())
            .unwrap();
        assert!(sum.is_approximate());
    }

    #[test]
    fn exact_remainder_uses_euclidean_rationals() {
        let lhs = Number::Rational(BigRational::new(7.into(), 2.into()));
        let rhs = Number::Integer(2);
        let remainder = lhs.rem_checked(&rhs).unwrap();
        assert_eq!(
            remainder.to_exact_rational().unwrap(),
            BigRational::new(3.into(), 2.into())
        );
    }

    #[test]
    fn abs_and_floor_preserve_exact_values() {
        let value = Number::Integer(-3);
        assert_eq!(value.abs_checked().unwrap(), Number::Integer(3));
        let half = Number::Rational(BigRational::new(3.into(), 2.into()));
        assert_eq!(half.floor_checked().unwrap(), Number::Integer(1));
    }

    proptest! {
        #[test]
        fn integer_addition_is_commutative(lhs in -1_000_000i64..1_000_000, rhs in -1_000_000i64..1_000_000) {
            let left = Number::Integer(lhs);
            let right = Number::Integer(rhs);
            prop_assert_eq!(left.add_checked(&right).unwrap(), right.add_checked(&left).unwrap());
        }

        #[test]
        fn integer_addition_has_identity(value in -1_000_000i64..1_000_000) {
            let number = Number::Integer(value);
            prop_assert_eq!(number.add_checked(&Number::Integer(0)).unwrap(), number);
        }

        #[test]
        fn exact_division_round_trips(numerator in -10_000i64..10_000, denominator in -10_000i64..10_000) {
            prop_assume!(denominator != 0);
            let n = Number::Integer(numerator);
            let d = Number::Integer(denominator);
            let quotient = n.div_checked(&d).unwrap();
            let recovered = quotient.mul_checked(&d).unwrap();
            prop_assert_eq!(recovered.to_exact_rational().unwrap(), n.to_exact_rational().unwrap());
        }

        #[test]
        fn integer_literal_round_trips_through_number(value in -1_000_000i64..1_000_000) {
            let text = value.to_string();
            let parsed = NumericLiteral::parse(&text).unwrap().to_number();
            prop_assert_eq!(&parsed, &Number::Integer(value));
            prop_assert_eq!(parsed.to_string(), text);
        }
    }
}
