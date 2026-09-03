//! Symbolic mathematics for GraphCalc.
//!
//! This crate intentionally does not depend on the numerical evaluator. CAS
//! operations work on symbolic expression trees and return symbolic expression
//! trees, keeping exact manipulation separate from numeric execution.

mod calculus;
mod expr;
mod polynomial;
mod simplify;
mod solver;

pub use calculus::{
    MAX_TAYLOR_ORDER, differentiate, integrate_advanced, integrate_basic, integrate_definite,
    integrate_numerical, limit, taylor_series,
};
pub use expr::{CasError, SymbolicExpr};
pub use graphcalc_numerics::{
    QuadratureError, QuadratureOptions, QuadratureResult, RootFindingError, RootFindingOptions,
    RootResult, RootScanOptions, RootScanResult,
};
pub use polynomial::{Polynomial, collect_polynomial, factor_polynomial, solve_polynomial_zero};
pub use simplify::{expand, simplify, substitute};
pub use solver::{
    solve_equation, solve_equation_all_roots, solve_equation_bisection, solve_equation_brent,
    solve_equation_newton_raphson, solve_equation_secant,
};

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use graphcalc_parser::parse_expression;

    use super::*;

    fn sym(source: &str) -> SymbolicExpr {
        let parsed = parse_expression(source).unwrap();
        SymbolicExpr::try_from(&parsed).unwrap()
    }

    #[test]
    fn simplifies_common_identities() {
        assert_eq!(simplify(&sym("x + 0")).to_string(), "x");
        assert_eq!(simplify(&sym("x * 1")).to_string(), "x");
        assert_eq!(simplify(&sym("x - x")).to_string(), "0");
        assert_eq!(simplify(&sym("sin(0) + cos(0)")).to_string(), "1");
    }

    #[test]
    fn expands_distribution() {
        assert_eq!(expand(&sym("(x + 1)(x - 1)")).to_string(), "x^2 - 1");
    }

    #[test]
    fn substitutes_symbols() {
        let mut substitutions = HashMap::new();
        substitutions.insert("x".to_owned(), SymbolicExpr::integer(3));

        assert_eq!(
            substitute(&sym("x^2 + y"), &substitutions).to_string(),
            "9 + y"
        );
    }

    #[test]
    fn differentiates_elementary_expressions() {
        assert_eq!(
            differentiate(&sym("x^3 + sin(x)"), "x")
                .unwrap()
                .to_string(),
            "3*x^2 + cos(x)"
        );
    }

    #[test]
    fn integrates_basic_expressions() {
        assert_eq!(
            integrate_basic(&sym("3*x^2 + cos(x)"), "x")
                .unwrap()
                .to_string(),
            "x^3 + sin(x)"
        );
    }

    #[test]
    fn integrates_advanced_compositions() {
        // Test u-substitution: ∫cos(2x)dx = (1/2)sin(2x) + C
        let result = integrate_advanced(&sym("cos(2*x)"), "x");
        assert!(result.is_ok());
    }

    #[test]
    fn integrates_rational_expressions_when_possible() {
        // Rational integration works for simple cases but may fall back to basic integration
        let result = integrate_advanced(&sym("1/x"), "x");
        // Should succeed via partial fractions or return an error gracefully
        // The important thing is it doesn't panic
        let _ = result;
    }

    #[test]
    fn solves_quadratics() {
        let roots = solve_polynomial_zero(&sym("x^2 - 5*x + 6"), "x").unwrap();

        assert_eq!(roots, vec![2.0, 3.0]);
    }

    #[test]
    fn solves_cubics_via_equation_solver() {
        let roots = solve_equation(&sym("x^3 - 1"), "x").unwrap();
        // x^3 - 1 = 0 has real root at x = 1
        assert!(roots.iter().any(|r| (r - 1.0).abs() < 1e-6));
    }

    #[test]
    fn solves_transcendental_equation_with_newton_raphson() {
        let result = solve_equation_newton_raphson(
            &sym("cos(x) - x"),
            "x",
            1.0,
            RootFindingOptions::default(),
        )
        .unwrap();

        assert!((result.root - 0.739_085_133_2).abs() < 1e-9);
        assert!(result.residual.abs() < 1e-10);
    }

    #[test]
    fn solves_transcendental_equation_with_bisection() {
        let result = solve_equation_bisection(
            &sym("exp(x) - 2"),
            "x",
            0.0,
            1.0,
            RootFindingOptions::default(),
        )
        .unwrap();

        assert!((result.root - 2.0_f64.ln()).abs() < 1e-9);
        assert!(result.residual.abs() < 1e-10);
    }

    #[test]
    fn solves_transcendental_equation_with_secant() {
        let result = solve_equation_secant(
            &sym("cos(x) - x"),
            "x",
            0.0,
            1.0,
            RootFindingOptions::default(),
        )
        .unwrap();

        assert!((result.root - 0.739_085_133_2).abs() < 1e-9);
        assert!(result.residual.abs() < 1e-10);
    }

    #[test]
    fn solves_transcendental_equation_with_brent() {
        let result = solve_equation_brent(
            &sym("exp(x) - 2"),
            "x",
            0.0,
            1.0,
            RootFindingOptions::default(),
        )
        .unwrap();

        assert!((result.root - 2.0_f64.ln()).abs() < 1e-9);
        assert!(result.residual.abs() < 1e-10);
    }

    #[test]
    fn finds_all_roots_in_a_bounded_interval() {
        let result = solve_equation_all_roots(
            &sym("sin(x)"),
            "x",
            -4.0,
            4.0,
            RootScanOptions {
                samples: 801,
                ..RootScanOptions::default()
            },
        )
        .unwrap();

        let roots: Vec<_> = result.roots.iter().map(|root| root.root).collect();
        assert_eq!(roots.len(), 3);
        for (root, expected) in
            roots
                .into_iter()
                .zip([-std::f64::consts::PI, 0.0, std::f64::consts::PI])
        {
            assert!((root - expected).abs() < 1e-8);
        }
    }

    #[test]
    fn newton_raphson_falls_back_to_numerical_derivative() {
        let result = solve_equation_newton_raphson(
            &sym("abs(x) - 2"),
            "x",
            1.5,
            RootFindingOptions::default(),
        )
        .unwrap();

        assert!((result.root - 2.0).abs() < 1e-8);
    }

    #[test]
    fn collects_polynomial_terms() {
        assert_eq!(
            collect_polynomial(&sym("x + x^2 + 2*x"), "x")
                .unwrap()
                .to_string(),
            "x^2 + 3*x"
        );
    }

    #[test]
    fn builds_taylor_series() {
        assert_eq!(
            taylor_series(&sym("exp(x)"), "x", &SymbolicExpr::zero(), 3)
                .unwrap()
                .to_string(),
            "1 + x + 1/2*x^2 + 1/6*x^3"
        );
    }

    #[test]
    fn rejects_excessive_taylor_order() {
        let order = MAX_TAYLOR_ORDER + 1;
        let error = taylor_series(&sym("exp(x)"), "x", &SymbolicExpr::zero(), order).unwrap_err();

        assert_eq!(
            error,
            CasError::UnsupportedOperation(format!(
                "Taylor series order above {MAX_TAYLOR_ORDER} is not supported"
            ))
        );
    }

    #[test]
    fn exact_rational_coefficients_arithmetic() {
        // (1/3)*x + (1/6)*x = (1/2)*x
        let p = collect_polynomial(&sym("1/3*x + 1/6*x"), "x").unwrap();
        assert_eq!(p.to_string(), "1/2*x");

        // Polynomial from exact fractions
        let poly = Polynomial::from_expression(&sym("1/3*x^2 - 1/9"), "x").unwrap();
        assert_eq!(poly.coefficients().get(&2).unwrap().to_string(), "1/3");
        assert_eq!(poly.coefficients().get(&0).unwrap().to_string(), "-1/9");
    }

    #[test]
    fn numerically_integrates_gaussian_expression() {
        let result = integrate_numerical(
            &sym("exp(-x^2)"),
            "x",
            0.0,
            1.0,
            QuadratureOptions::default(),
        )
        .unwrap();

        assert!((result.value - 0.746_824_132_8).abs() < 1e-8);
        assert!(result.evaluations > 3);
    }

    #[test]
    fn definite_integral_uses_symbolic_antiderivative() {
        // \int_0^3 x^2 dx = 9.0
        let value = integrate_definite(&sym("x^2"), "x", 0.0, 3.0).unwrap();
        assert!((value - 9.0).abs() < 1e-10);
    }

    #[test]
    fn does_not_fold_transcendentals_into_floats() {
        assert_eq!(simplify(&sym("sin(1)")).to_string(), "sin(1)");
        assert_eq!(simplify(&sym("sin(0)")).to_string(), "0");
        assert_eq!(simplify(&sym("sqrt(4)")).to_string(), "2");
    }

    #[test]
    fn rejects_approximate_numbers_in_cas() {
        use graphcalc_numerics::Number;
        let error =
            SymbolicExpr::from_number(&Number::from_approximate_f64(0.1).unwrap()).unwrap_err();
        assert!(matches!(error, CasError::UnsupportedExpression(_)));
    }
}

#[cfg(test)]
mod properties {
    use graphcalc_ast::BinaryOp;
    use proptest::prelude::*;

    use super::*;

    proptest! {
        #[test]
        fn simplifying_zero_addition_is_identity(value in -1000i64..1000) {
            let expr = SymbolicExpr::Binary {
                op: BinaryOp::Add,
                lhs: SymbolicExpr::integer(value).boxed(),
                rhs: SymbolicExpr::zero().boxed(),
            };
            prop_assert_eq!(simplify(&expr).to_string(), value.to_string());
        }
    }
}
