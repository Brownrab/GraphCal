use std::collections::HashMap;

use graphcalc_ast::BinaryOp;
use graphcalc_numerics::{
    RootFindingOptions, RootResult, RootScanOptions, RootScanResult, find_all_roots, try_bisection,
    try_brent, try_newton_raphson, try_secant,
};
use num_traits::ToPrimitive;

use crate::calculus::differentiate;
use crate::expr::{CasError, SymbolicExpr, add, div, mul, pow, sub};
use crate::polynomial::{Polynomial, solve_polynomial_zero};
use crate::simplify::substitute;

/// Solves an equation of the form expr = 0 for the given variable.
///
/// Attempts to find all solutions, trying increasingly advanced techniques
/// from basic polynomial solving up to numerical methods for transcendental equations.
///
/// # Errors
///
/// Returns an error if no solution method is applicable.
///
/// # Examples
///
/// ```
/// use graphcalc_cas::{solve_equation, SymbolicExpr};
///
/// let solutions = solve_equation(&SymbolicExpr::symbol("x"), "x").unwrap();
/// assert_eq!(solutions, vec![0.0]);
/// ```
pub fn solve_equation(expr: &SymbolicExpr, variable: &str) -> Result<Vec<f64>, CasError> {
    // First try polynomial solving (covers linear, quadratic, cubic, quartic)
    if let Ok(solutions) = solve_polynomial_equation(expr, variable) {
        return Ok(solutions);
    }

    // Try clearing denominators for rational equations
    if let Ok(solutions) = solve_rational_equation(expr, variable) {
        return Ok(solutions);
    }

    // Try handling radical equations
    if let Ok(solutions) = solve_radical_equation(expr, variable) {
        return Ok(solutions);
    }

    // For transcendental equations, fall back to error
    Err(CasError::UnsupportedOperation(
        "equation is not polynomial, rational, or radical; use a numerical root solver with estimates or a bounded interval".to_owned(),
    ))
}

/// Solves an equation with Newton-Raphson from an initial guess.
///
/// The symbolic derivative is used when it can be evaluated. Expressions that
/// do not have a supported symbolic derivative use a central-difference
/// approximation instead.
///
/// # Errors
///
/// Returns a [`CasError`] when the expression cannot be evaluated or the
/// numerical method does not converge.
///
/// # Examples
///
/// ```
/// use graphcalc_ast::BinaryOp;
/// use graphcalc_cas::{RootFindingOptions, SymbolicExpr, solve_equation_newton_raphson};
///
/// let expression = SymbolicExpr::Binary {
///     op: BinaryOp::Sub,
///     lhs: SymbolicExpr::call("cos", vec![SymbolicExpr::symbol("x")]).boxed(),
///     rhs: SymbolicExpr::symbol("x").boxed(),
/// };
/// let result = solve_equation_newton_raphson(
///     &expression,
///     "x",
///     1.0,
///     RootFindingOptions::default(),
/// )
/// .unwrap();
/// assert!((result.root - 0.739_085_133_2).abs() < 1e-9);
/// ```
pub fn solve_equation_newton_raphson(
    expr: &SymbolicExpr,
    variable: &str,
    initial_guess: f64,
    options: RootFindingOptions,
) -> Result<RootResult, CasError> {
    let derivative_expr = differentiate(expr, variable).ok();
    let function = |x| evaluate_numeric_at(expr, variable, x);
    let derivative = |x| {
        if let Some(derivative_expr) = derivative_expr.as_ref()
            && let Ok(value) = evaluate_numeric_at(derivative_expr, variable, x)
        {
            return Ok(value);
        }
        numerical_derivative(expr, variable, x)
    };

    Ok(try_newton_raphson(
        function,
        derivative,
        initial_guess,
        options,
    )?)
}

/// Solves an equation with bisection on a sign-changing interval.
///
/// The interval endpoints may be supplied in either order. The function must
/// be defined at both endpoints and have opposite signs unless an endpoint is
/// already a root.
///
/// # Errors
///
/// Returns a [`CasError`] when the expression cannot be evaluated, the
/// interval does not bracket a root, or the method does not converge.
///
/// # Examples
///
/// ```
/// use graphcalc_ast::BinaryOp;
/// use graphcalc_cas::{RootFindingOptions, SymbolicExpr, solve_equation_bisection};
///
/// let expression = SymbolicExpr::Binary {
///     op: BinaryOp::Sub,
///     lhs: SymbolicExpr::call("exp", vec![SymbolicExpr::symbol("x")]).boxed(),
///     rhs: SymbolicExpr::number(2.0).boxed(),
/// };
/// let result = solve_equation_bisection(
///     &expression,
///     "x",
///     0.0,
///     1.0,
///     RootFindingOptions::default(),
/// )
/// .unwrap();
/// assert!((result.root - 2.0_f64.ln()).abs() < 1e-9);
/// ```
pub fn solve_equation_bisection(
    expr: &SymbolicExpr,
    variable: &str,
    left: f64,
    right: f64,
    options: RootFindingOptions,
) -> Result<RootResult, CasError> {
    let function = |x| evaluate_numeric_at(expr, variable, x);
    Ok(try_bisection(function, left, right, options)?)
}

/// Solves an equation with the secant method from two initial estimates.
///
/// Secant does not require a symbolic derivative, but unlike bracketed methods
/// it may diverge or encounter identical function values.
///
/// # Errors
///
/// Returns a [`CasError`] when the expression cannot be evaluated or the
/// numerical method does not converge.
pub fn solve_equation_secant(
    expr: &SymbolicExpr,
    variable: &str,
    first: f64,
    second: f64,
    options: RootFindingOptions,
) -> Result<RootResult, CasError> {
    let function = |x| evaluate_numeric_at(expr, variable, x);
    Ok(try_secant(function, first, second, options)?)
}

/// Solves an equation with Brent's method on a sign-changing interval.
///
/// Brent's method retains a bracket like bisection while using safeguarded
/// interpolation steps, so it is normally faster than bisection when the
/// interval is known to contain a sign-changing root.
///
/// # Errors
///
/// Returns a [`CasError`] when the expression cannot be evaluated, the
/// interval does not bracket a root, or the method does not converge.
pub fn solve_equation_brent(
    expr: &SymbolicExpr,
    variable: &str,
    left: f64,
    right: f64,
    options: RootFindingOptions,
) -> Result<RootResult, CasError> {
    let function = |x| evaluate_numeric_at(expr, variable, x);
    Ok(try_brent(function, left, right, options)?)
}

/// Finds distinct real roots of an equation in a bounded interval.
///
/// The interval is sampled uniformly, and each sign-changing subinterval is
/// refined with Brent's method. Grid points where the expression is undefined
/// are skipped and reported through [`RootScanResult::skipped_samples`]. The
/// result is therefore a bounded numerical search rather than a proof that an
/// arbitrary oscillatory expression has no additional roots.
///
/// # Errors
///
/// Returns a [`CasError`] for invalid scan options or when the expression
/// cannot be evaluated at any grid sample.
pub fn solve_equation_all_roots(
    expr: &SymbolicExpr,
    variable: &str,
    left: f64,
    right: f64,
    options: RootScanOptions,
) -> Result<RootScanResult, CasError> {
    let result = find_all_roots(
        |x| evaluate_numeric_at(expr, variable, x).unwrap_or(f64::NAN),
        left,
        right,
        options,
    )?;
    if result.skipped_samples == result.samples {
        return Err(CasError::UnsupportedOperation(
            "could not evaluate the expression at any root-scan sample".to_owned(),
        ));
    }
    Ok(result)
}

/// Solves polynomial equations up to degree 4.
fn solve_polynomial_equation(expr: &SymbolicExpr, variable: &str) -> Result<Vec<f64>, CasError> {
    let polynomial = Polynomial::from_expression(expr, variable)?;

    let Some(degree) = polynomial.degree() else {
        return Ok(Vec::new());
    };

    match degree {
        0 => Ok(Vec::new()),
        1 | 2 => solve_polynomial_zero(expr, variable),
        3 => solve_cubic_equation(&polynomial, variable),
        4 => solve_quartic_equation(&polynomial, variable),
        _ => Err(CasError::UnsupportedOperation(format!(
            "polynomial solving for degree {degree} not yet supported"
        ))),
    }
}

/// Solves a cubic polynomial equation ax³ + bx² + cx + d = 0 using Cardano's formula.
fn solve_cubic_equation(poly: &Polynomial, variable: &str) -> Result<Vec<f64>, CasError> {
    let coeffs = poly.coefficients();
    let a = coeffs.get(&3).and_then(|c| c.to_f64()).unwrap_or(0.0);
    let b = coeffs.get(&2).and_then(|c| c.to_f64()).unwrap_or(0.0);
    let c = coeffs.get(&1).and_then(|c| c.to_f64()).unwrap_or(0.0);
    let d = coeffs.get(&0).and_then(|c| c.to_f64()).unwrap_or(0.0);

    if a.abs() < 1e-12 {
        // Not actually cubic, solve as quadratic
        return Err(CasError::NotPolynomial(variable.to_string()));
    }

    // Normalize to monic polynomial
    let a_inv = 1.0 / a;
    let b = b * a_inv;
    let c = c * a_inv;
    let d = d * a_inv;

    // Convert to depressed cubic t³ + pt + q = 0
    let p = c - b * b / 3.0;
    let q = 2.0 * b * b * b / 27.0 - b * c / 3.0 + d;

    // Compute the cubic roots
    let cardano_arg = q * q / 4.0 + p * p * p / 27.0;

    let mut roots = Vec::new();

    if cardano_arg.abs() < 1e-12 {
        // Multiple roots case
        if p.abs() < 1e-12 && q.abs() < 1e-12 {
            // Triple root
            let root = -b / 3.0;
            roots.push(root);
        } else {
            // One simple and one double root
            let root1 = -3.0 * q / p - b / 3.0;
            let root2 = 3.0 * q / (2.0 * p) - b / 3.0;
            roots.push(root1);
            roots.push(root2);
        }
    } else {
        // Three distinct roots (potentially)
        let sqrt_arg = cardano_arg.sqrt();
        let c_1 = ((-q / 2.0 + sqrt_arg).abs().powf(1.0 / 3.0))
            * if -q / 2.0 + sqrt_arg >= 0.0 {
                1.0
            } else {
                -1.0
            };
        let c_2 = if c_1.abs() > 1e-12 {
            -p / (3.0 * c_1)
        } else {
            ((-q / 2.0 - sqrt_arg).abs().powf(1.0 / 3.0))
                * if -q / 2.0 - sqrt_arg >= 0.0 {
                    1.0
                } else {
                    -1.0
                }
        };

        // Three roots from Cardano formula
        for k in 0..3 {
            let angle = 2.0 * std::f64::consts::PI * (k as f64) / 3.0;
            let zeta_real = angle.cos();

            let t = c_1 * zeta_real + c_2 * zeta_real - b / 3.0;
            roots.push(t);
        }
    }

    // Filter real roots and apply back-substitution
    let offset = b / 3.0;
    let mut real_roots: Vec<f64> = roots
        .into_iter()
        .map(|t| t - offset)
        .filter(|r| r.is_finite())
        .collect();

    // Deduplicate roots (approximately)
    real_roots.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    real_roots.dedup_by(|a, b| (*a - *b).abs() < 1e-9);

    Ok(real_roots)
}

/// Solves a quartic polynomial equation ax⁴ + bx³ + cx² + dx + e = 0 using Ferrari's method.
fn solve_quartic_equation(poly: &Polynomial, variable: &str) -> Result<Vec<f64>, CasError> {
    let coeffs = poly.coefficients();
    let a = coeffs.get(&4).and_then(|c| c.to_f64()).unwrap_or(0.0);
    let b = coeffs.get(&3).and_then(|c| c.to_f64()).unwrap_or(0.0);
    let c = coeffs.get(&2).and_then(|c| c.to_f64()).unwrap_or(0.0);
    let d = coeffs.get(&1).and_then(|c| c.to_f64()).unwrap_or(0.0);
    let e = coeffs.get(&0).and_then(|c| c.to_f64()).unwrap_or(0.0);

    if a.abs() < 1e-12 {
        return Err(CasError::NotPolynomial(variable.to_string()));
    }

    // Normalize
    let a_inv = 1.0 / a;
    let b = b * a_inv;
    let c = c * a_inv;
    let d = d * a_inv;
    let e = e * a_inv;

    // Convert to depressed quartic
    let p = c - 3.0 * b * b / 8.0;
    let q = d + b * b * b / 8.0 - b * c / 2.0;
    let r = e - 3.0 * b * b * b * b / 256.0 + b * b * c / 16.0 - b * d / 4.0;

    // Solve the resolvent cubic: y³ + 2py² + (p² + r)y - q² = 0
    let resolvent_expr = add(
        add(
            add(
                pow(SymbolicExpr::symbol("y"), SymbolicExpr::number(3.0)),
                mul(
                    SymbolicExpr::number(2.0 * p),
                    pow(SymbolicExpr::symbol("y"), SymbolicExpr::number(2.0)),
                ),
            ),
            mul(SymbolicExpr::number(p * p + r), SymbolicExpr::symbol("y")),
        ),
        SymbolicExpr::number(-q * q),
    );

    let resolvent_poly = Polynomial::from_expression(&resolvent_expr, "y")?;
    let y = match solve_cubic_equation(&resolvent_poly, "y")? {
        roots if !roots.is_empty() => roots[0],
        _ => {
            return Err(CasError::UnsupportedOperation(
                "resolvent cubic has no roots".to_owned(),
            ));
        }
    };

    // Now solve two quadratics
    let sqrt_term = (2.0 * y - p).sqrt();
    let sqrt_term_abs = sqrt_term.abs();

    let mut roots = Vec::new();

    if sqrt_term_abs > 1e-12 {
        // Solve x² + (√(2y-p))*x + (y + √(4y² - 4q²/2y-p)) = 0
        let discriminant1 = y + q / sqrt_term_abs;
        let discriminant2 = y - q / sqrt_term_abs;

        // First quadratic
        let disc1 = sqrt_term_abs * sqrt_term_abs - 4.0 * discriminant1;
        if disc1.abs() > 1e-12 {
            let sqrt_disc1 = disc1.sqrt();
            roots.push(-sqrt_term_abs / 2.0 + sqrt_disc1 / 2.0 - b / 4.0);
            roots.push(-sqrt_term_abs / 2.0 - sqrt_disc1 / 2.0 - b / 4.0);
        }

        // Second quadratic
        let disc2 = sqrt_term_abs * sqrt_term_abs - 4.0 * discriminant2;
        if disc2.abs() > 1e-12 {
            let sqrt_disc2 = disc2.sqrt();
            roots.push(sqrt_term_abs / 2.0 + sqrt_disc2 / 2.0 - b / 4.0);
            roots.push(sqrt_term_abs / 2.0 - sqrt_disc2 / 2.0 - b / 4.0);
        }
    } else {
        // Degenerate case: two repeated quadratics
        let disc = 4.0 * y - 4.0 * q * q / (y.max(1e-12));
        if disc >= 0.0 {
            let sqrt_disc = disc.sqrt();
            roots.push(-b / 4.0 + sqrt_disc / 2.0);
            roots.push(-b / 4.0 - sqrt_disc / 2.0);
            roots.push(-b / 4.0 + sqrt_disc / 2.0);
            roots.push(-b / 4.0 - sqrt_disc / 2.0);
        }
    }

    Ok(roots.into_iter().filter(|r| r.is_finite()).collect())
}

/// Solves rational equations by clearing denominators.
fn solve_rational_equation(expr: &SymbolicExpr, variable: &str) -> Result<Vec<f64>, CasError> {
    // Check if expression contains division
    if !contains_division(expr) {
        return Err(CasError::NotPolynomial(variable.to_string()));
    }

    // Recursively find common denominator and convert to polynomial
    if let Ok(cleared) = clear_denominators(expr, variable) {
        return solve_polynomial_equation(&cleared, variable);
    }

    Err(CasError::UnsupportedOperation(
        "cannot clear denominators".to_owned(),
    ))
}

fn contains_division(expr: &SymbolicExpr) -> bool {
    match expr {
        SymbolicExpr::Binary {
            op: BinaryOp::Div, ..
        } => true,
        SymbolicExpr::Binary { lhs, rhs, .. } => contains_division(lhs) || contains_division(rhs),
        SymbolicExpr::Unary { rhs, .. } => contains_division(rhs),
        SymbolicExpr::FunctionCall { args, .. } => args.iter().any(contains_division),
        _ => false,
    }
}

fn clear_denominators(expr: &SymbolicExpr, _variable: &str) -> Result<SymbolicExpr, CasError> {
    match expr {
        SymbolicExpr::Binary {
            op: BinaryOp::Div,
            lhs,
            rhs,
        } => {
            // For a/b, multiply through by b
            Ok(mul(lhs.as_ref().clone(), rhs.as_ref().clone()))
        }
        SymbolicExpr::Binary { op, lhs, rhs } => {
            let lhs_cleared =
                clear_denominators(lhs, _variable).unwrap_or_else(|_| lhs.as_ref().clone());
            let rhs_cleared =
                clear_denominators(rhs, _variable).unwrap_or_else(|_| rhs.as_ref().clone());

            match op {
                BinaryOp::Add => Ok(add(lhs_cleared, rhs_cleared)),
                BinaryOp::Sub => Ok(sub(lhs_cleared, rhs_cleared)),
                BinaryOp::Mul => Ok(mul(lhs_cleared, rhs_cleared)),
                BinaryOp::Div => Ok(div(lhs_cleared, rhs_cleared)),
                BinaryOp::Rem => Ok(SymbolicExpr::Binary {
                    op: BinaryOp::Rem,
                    lhs: lhs_cleared.boxed(),
                    rhs: rhs_cleared.boxed(),
                }),
                BinaryOp::Pow => Ok(pow(lhs_cleared, rhs_cleared)),
            }
        }
        _ => Err(CasError::UnsupportedOperation(
            "cannot clear denominators for this form".to_owned(),
        )),
    }
}

/// Solves radical equations by repeatedly isolating and squaring.
fn solve_radical_equation(expr: &SymbolicExpr, variable: &str) -> Result<Vec<f64>, CasError> {
    // Check if expression contains radicals (sqrt, cbrt, etc)
    if !contains_radical(expr) {
        return Err(CasError::NotPolynomial(variable.to_string()));
    }

    // Isolate the radical and square both sides
    // This is a simplified approach; a full implementation would need more care
    let squared = square_both_sides(expr);

    // Try to solve the resulting polynomial
    if let Ok(solutions) = solve_polynomial_equation(&squared, variable) {
        // Verify solutions (radicals can introduce extraneous solutions)
        let mut verified = Vec::new();
        for sol in solutions {
            let mut subs = HashMap::new();
            subs.insert(variable.to_owned(), SymbolicExpr::number(sol));
            let result = substitute(expr, &subs);
            if let Some(val) = evaluate_numeric(&result)
                && val.abs() < 1e-9
            {
                verified.push(sol);
            }
        }
        return Ok(verified);
    }

    Err(CasError::UnsupportedOperation(
        "radical equation solving failed".to_owned(),
    ))
}

fn contains_radical(expr: &SymbolicExpr) -> bool {
    match expr {
        SymbolicExpr::FunctionCall { name, .. } => {
            matches!(name.as_str(), "sqrt" | "cbrt")
        }
        SymbolicExpr::Binary { lhs, rhs, .. } => contains_radical(lhs) || contains_radical(rhs),
        SymbolicExpr::Unary { rhs, .. } => contains_radical(rhs),
        _ => false,
    }
}

fn square_both_sides(expr: &SymbolicExpr) -> SymbolicExpr {
    pow(expr.clone(), SymbolicExpr::number(2.0))
}

fn evaluate_numeric(expr: &SymbolicExpr) -> Option<f64> {
    evaluate_numeric_at(expr, "", 0.0).ok()
}

pub(crate) fn evaluate_numeric_at(
    expr: &SymbolicExpr,
    variable: &str,
    value: f64,
) -> Result<f64, CasError> {
    let result = match expr {
        SymbolicExpr::Number(number) => number.to_f64().ok_or_else(|| {
            CasError::UnsupportedOperation("numeric value is outside f64 range".to_owned())
        })?,
        SymbolicExpr::Symbol(name) if !variable.is_empty() && name == variable => value,
        SymbolicExpr::Symbol(name) => match name.as_str() {
            "pi" | "π" => std::f64::consts::PI,
            "e" => std::f64::consts::E,
            "tau" | "τ" => std::f64::consts::TAU,
            "phi" | "φ" => 1.618_033_988_749_895,
            _ => {
                return Err(CasError::UnsupportedOperation(format!(
                    "cannot evaluate symbol `{name}` numerically"
                )));
            }
        },
        SymbolicExpr::Unary { op, rhs } => {
            let rhs = evaluate_numeric_at(rhs, variable, value)?;
            match op {
                graphcalc_ast::UnaryOp::Pos => rhs,
                graphcalc_ast::UnaryOp::Neg => -rhs,
            }
        }
        SymbolicExpr::Binary { op, lhs, rhs } => {
            let lhs = evaluate_numeric_at(lhs, variable, value)?;
            let rhs = evaluate_numeric_at(rhs, variable, value)?;
            match op {
                BinaryOp::Add => lhs + rhs,
                BinaryOp::Sub => lhs - rhs,
                BinaryOp::Mul => lhs * rhs,
                BinaryOp::Div if rhs != 0.0 => lhs / rhs,
                BinaryOp::Div => {
                    return Err(CasError::DivisionByZero);
                }
                BinaryOp::Rem if rhs != 0.0 => lhs % rhs,
                BinaryOp::Rem => {
                    return Err(CasError::DivisionByZero);
                }
                BinaryOp::Pow => lhs.powf(rhs),
            }
        }
        SymbolicExpr::Factorial { value: argument } => {
            let argument = evaluate_numeric_at(argument, variable, value)?;
            if !argument.is_finite()
                || argument < 0.0
                || argument.fract() != 0.0
                || argument > 170.0
            {
                return Err(CasError::UnsupportedOperation(
                    "factorial requires an integer from 0 to 170".to_owned(),
                ));
            }
            (1..=argument as u64).fold(1.0, |product, factor| product * factor as f64)
        }
        SymbolicExpr::FunctionCall { name, args } => {
            let values = args
                .iter()
                .map(|argument| evaluate_numeric_at(argument, variable, value))
                .collect::<Result<Vec<_>, _>>()?;
            evaluate_function(name, &values)?
        }
    };

    if result.is_finite() {
        Ok(result)
    } else {
        Err(CasError::UnsupportedOperation(
            "numeric evaluation produced a non-finite value".to_owned(),
        ))
    }
}

fn evaluate_function(name: &str, args: &[f64]) -> Result<f64, CasError> {
    let name = name.to_ascii_lowercase();
    let unary = |function: fn(f64) -> f64| {
        if args.len() != 1 {
            return Err(CasError::UnsupportedOperation(format!(
                "function `{name}` expects one argument"
            )));
        }
        Ok(function(args[0]))
    };

    let value = match name.as_str() {
        "sin" => unary(f64::sin)?,
        "cos" => unary(f64::cos)?,
        "tan" => unary(f64::tan)?,
        "sec" => unary(|value| 1.0 / value.cos())?,
        "asin" => unary(f64::asin)?,
        "acos" => unary(f64::acos)?,
        "atan" => unary(f64::atan)?,
        "sinh" => unary(f64::sinh)?,
        "cosh" => unary(f64::cosh)?,
        "tanh" => unary(f64::tanh)?,
        "ln" => {
            if args.len() != 1 || args[0] <= 0.0 {
                return Err(CasError::UnsupportedOperation(
                    "ln requires one positive argument".to_owned(),
                ));
            }
            args[0].ln()
        }
        "log" => match args {
            [value] if *value > 0.0 => value.log10(),
            [value, base] if *value > 0.0 && *base > 0.0 && *base != 1.0 => value.log(*base),
            _ => {
                return Err(CasError::UnsupportedOperation(
                    "log requires one positive argument or a positive value and base".to_owned(),
                ));
            }
        },
        "exp" => unary(f64::exp)?,
        "sqrt" => {
            if args.len() != 1 || args[0] < 0.0 {
                return Err(CasError::UnsupportedOperation(
                    "sqrt requires one non-negative argument".to_owned(),
                ));
            }
            args[0].sqrt()
        }
        "cbrt" => unary(f64::cbrt)?,
        "abs" => unary(f64::abs)?,
        "floor" => unary(f64::floor)?,
        "ceil" => unary(f64::ceil)?,
        "round" => unary(f64::round)?,
        "pow" => match args {
            [base, exponent] => base.powf(*exponent),
            _ => {
                return Err(CasError::UnsupportedOperation(
                    "pow expects two arguments".to_owned(),
                ));
            }
        },
        "min" if !args.is_empty() => args.iter().copied().fold(f64::INFINITY, f64::min),
        "max" if !args.is_empty() => args.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        _ => {
            return Err(CasError::UnsupportedOperation(format!(
                "cannot evaluate function `{name}` numerically"
            )));
        }
    };

    if value.is_finite() {
        Ok(value)
    } else {
        Err(CasError::UnsupportedOperation(format!(
            "function `{name}` produced a non-finite value"
        )))
    }
}

fn numerical_derivative(expr: &SymbolicExpr, variable: &str, x: f64) -> Result<f64, CasError> {
    let step = (1e-6 * (1.0 + x.abs())).max(1e-8);
    let left = x - step;
    let right = x + step;
    if !left.is_finite() || !right.is_finite() {
        return Err(CasError::UnsupportedOperation(
            "cannot form a finite numerical derivative step".to_owned(),
        ));
    }
    let left_value = evaluate_numeric_at(expr, variable, left)?;
    let right_value = evaluate_numeric_at(expr, variable, right)?;
    let derivative = (right_value - left_value) / (2.0 * step);
    if derivative.is_finite() {
        Ok(derivative)
    } else {
        Err(CasError::UnsupportedOperation(
            "numerical derivative produced a non-finite value".to_owned(),
        ))
    }
}
