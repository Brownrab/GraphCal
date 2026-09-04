use std::collections::HashMap;

use graphcalc_ast::{BinaryOp, UnaryOp};
use graphcalc_numerics::{QuadratureOptions, QuadratureResult, try_adaptive_simpson};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::One;

use crate::expr::{
    CasError, SymbolicExpr, add, approx_zero, div, is_integer, is_one, mul, neg, pow, sub,
};
use crate::simplify::{require_nonzero, simplify, substitute};
use crate::solver::evaluate_numeric_at;

/// Maximum Taylor polynomial order accepted by the current symbolic engine.
///
/// This limit keeps user input from triggering arithmetic overflow or extreme
/// expression growth while the CAS is still rule-based.
pub const MAX_TAYLOR_ORDER: usize = 32;

/// Differentiates `expr` with respect to `variable`.
///
/// # Errors
///
/// Returns an error for unsupported symbolic derivatives such as factorial.
///
/// # Examples
///
/// ```
/// use graphcalc_cas::{differentiate, SymbolicExpr};
///
/// let derivative = differentiate(&SymbolicExpr::symbol("x"), "x").unwrap();
/// assert_eq!(derivative.to_string(), "1");
/// ```
pub fn differentiate(expr: &SymbolicExpr, variable: &str) -> Result<SymbolicExpr, CasError> {
    Ok(simplify(&differentiate_inner(expr, variable)?))
}

/// Integrates a basic expression with respect to `variable`.
///
/// # Errors
///
/// Returns an error when no elementary rule is implemented for the expression.
///
/// # Examples
///
/// ```
/// use graphcalc_cas::{integrate_basic, SymbolicExpr};
///
/// let integral = integrate_basic(&SymbolicExpr::symbol("x"), "x").unwrap();
/// assert_eq!(integral.to_string(), "x^2/2");
/// ```
pub fn integrate_basic(expr: &SymbolicExpr, variable: &str) -> Result<SymbolicExpr, CasError> {
    Ok(simplify(&integrate_inner(expr, variable)?))
}

/// Integrates an expression using advanced techniques (u-substitution, integration by parts, etc).
///
/// # Errors
///
/// Returns an error when no rule is applicable.
///
/// # Examples
///
/// ```
/// use graphcalc_cas::{integrate_advanced, SymbolicExpr};
///
/// let integral = integrate_advanced(&SymbolicExpr::symbol("x"), "x").unwrap();
/// assert_eq!(integral.to_string(), "x^2/2");
/// ```
pub fn integrate_advanced(expr: &SymbolicExpr, variable: &str) -> Result<SymbolicExpr, CasError> {
    integrate_advanced_inner(expr, variable)
}

/// Approximates a definite integral of `expr` with respect to `variable` using adaptive quadrature.
///
/// # Errors
///
/// Returns a [`CasError`] when the integrand cannot be evaluated numerically or
/// quadrature fails to converge within the allowed budget.
///
/// # Examples
///
/// ```
/// use graphcalc_cas::{integrate_numerical, QuadratureOptions, SymbolicExpr};
///
/// let expr = SymbolicExpr::call("cos", vec![SymbolicExpr::symbol("x")]);
/// let result = integrate_numerical(
///     &expr,
///     "x",
///     0.0,
///     std::f64::consts::PI / 2.0,
///     QuadratureOptions::default(),
/// )
/// .unwrap();
/// assert!((result.value - 1.0).abs() < 1e-8);
/// ```
pub fn integrate_numerical(
    expr: &SymbolicExpr,
    variable: &str,
    a: f64,
    b: f64,
    options: QuadratureOptions,
) -> Result<QuadratureResult, CasError> {
    let function = |x| evaluate_numeric_at(expr, variable, x);
    Ok(try_adaptive_simpson(function, a, b, options)?)
}

/// Computes a definite integral, attempting exact symbolic evaluation first and falling
/// back to adaptive numerical quadrature.
///
/// # Errors
///
/// Returns a [`CasError`] when both symbolic and numerical methods fail.
///
/// # Examples
///
/// ```
/// use graphcalc_cas::{integrate_definite, SymbolicExpr};
///
/// // Exact polynomial integral \int_0^2 x^2 dx = 8/3 ≈ 2.6666666666666665
/// let expr = SymbolicExpr::Binary {
///     op: graphcalc_ast::BinaryOp::Pow,
///     lhs: SymbolicExpr::symbol("x").boxed(),
///     rhs: SymbolicExpr::integer(2).boxed(),
/// };
/// let value = integrate_definite(&expr, "x", 0.0, 2.0).unwrap();
/// assert!((value - 8.0 / 3.0).abs() < 1e-8);
/// ```
pub fn integrate_definite(
    expr: &SymbolicExpr,
    variable: &str,
    a: f64,
    b: f64,
) -> Result<f64, CasError> {
    if let Ok(antiderivative) =
        integrate_advanced(expr, variable).or_else(|_| integrate_basic(expr, variable))
        && let (Ok(fb), Ok(fa)) = (
            evaluate_numeric_at(&antiderivative, variable, b),
            evaluate_numeric_at(&antiderivative, variable, a),
        )
    {
        return Ok(fb - fa);
    }

    let result = integrate_numerical(expr, variable, a, b, QuadratureOptions::default())?;
    Ok(result.value)
}

/// Computes a basic direct-substitution limit.
///
/// # Errors
///
/// Returns an error when direct substitution produces an obvious division by zero.
///
/// # Examples
///
/// ```
/// use graphcalc_cas::{limit, SymbolicExpr};
///
/// let result = limit(&SymbolicExpr::symbol("x"), "x", &SymbolicExpr::integer(2)).unwrap();
/// assert_eq!(result.to_string(), "2");
/// ```
pub fn limit(
    expr: &SymbolicExpr,
    variable: &str,
    point: &SymbolicExpr,
) -> Result<SymbolicExpr, CasError> {
    let mut substitutions = HashMap::new();
    substitutions.insert(variable.to_owned(), point.clone());
    let candidate = substitute(expr, &substitutions);
    reject_obvious_zero_division(&candidate)?;
    Ok(simplify(&candidate))
}

/// Builds a Taylor polynomial around `about` up to `order`.
///
/// # Errors
///
/// Returns an error when any required derivative is unsupported.
///
/// # Examples
///
/// ```
/// use graphcalc_cas::{taylor_series, SymbolicExpr};
///
/// let series = taylor_series(&SymbolicExpr::call("exp", vec![SymbolicExpr::symbol("x")]), "x", &SymbolicExpr::zero(), 2).unwrap();
/// assert_eq!(series.to_string(), "1 + x + 1/2*x^2");
/// ```
pub fn taylor_series(
    expr: &SymbolicExpr,
    variable: &str,
    about: &SymbolicExpr,
    order: usize,
) -> Result<SymbolicExpr, CasError> {
    if order > MAX_TAYLOR_ORDER {
        return Err(CasError::UnsupportedOperation(format!(
            "Taylor series order above {MAX_TAYLOR_ORDER} is not supported"
        )));
    }

    let mut derivative = expr.clone();
    let mut result = SymbolicExpr::zero();

    for n in 0..=order {
        let value_at_about = limit(&derivative, variable, about)?;
        let coefficient = div(value_at_about, SymbolicExpr::from_bigint(factorial(n)));
        let term = if n == 0 {
            coefficient
        } else {
            let offset = simplify(&sub(SymbolicExpr::symbol(variable), about.clone()));
            let power = if n == 1 {
                offset
            } else {
                pow(offset, SymbolicExpr::integer(n as i64))
            };
            mul(coefficient, power)
        };
        result = add(result, term);
        derivative = differentiate(&derivative, variable)?;
    }

    Ok(simplify(&result))
}

fn differentiate_inner(expr: &SymbolicExpr, variable: &str) -> Result<SymbolicExpr, CasError> {
    match expr {
        SymbolicExpr::Number(_) => Ok(SymbolicExpr::zero()),
        SymbolicExpr::Symbol(name) => Ok(if name == variable {
            SymbolicExpr::one()
        } else {
            SymbolicExpr::zero()
        }),
        SymbolicExpr::Unary { op, rhs } => match op {
            UnaryOp::Pos => differentiate_inner(rhs, variable),
            UnaryOp::Neg => Ok(neg(differentiate_inner(rhs, variable)?)),
        },
        SymbolicExpr::Binary { op, lhs, rhs } => differentiate_binary(*op, lhs, rhs, variable),
        SymbolicExpr::Factorial { .. } => Err(CasError::UnsupportedOperation(
            "symbolic derivative of factorial".to_owned(),
        )),
        SymbolicExpr::FunctionCall { name, args } => differentiate_function(name, args, variable),
    }
}

fn differentiate_binary(
    op: BinaryOp,
    lhs: &SymbolicExpr,
    rhs: &SymbolicExpr,
    variable: &str,
) -> Result<SymbolicExpr, CasError> {
    let dl = differentiate_inner(lhs, variable)?;
    let dr = differentiate_inner(rhs, variable)?;
    Ok(match op {
        BinaryOp::Add => add(dl, dr),
        BinaryOp::Sub => sub(dl, dr),
        BinaryOp::Mul => add(mul(dl, rhs.clone()), mul(lhs.clone(), dr)),
        BinaryOp::Div => div(
            sub(mul(dl, rhs.clone()), mul(lhs.clone(), dr)),
            pow(rhs.clone(), SymbolicExpr::integer(2)),
        ),
        BinaryOp::Pow => differentiate_power(lhs, rhs, dl, dr),
        BinaryOp::Rem => {
            return Err(CasError::UnsupportedOperation(
                "symbolic derivative of remainder".to_owned(),
            ));
        }
    })
}

fn differentiate_power(
    base: &SymbolicExpr,
    exponent: &SymbolicExpr,
    d_base: SymbolicExpr,
    d_exponent: SymbolicExpr,
) -> SymbolicExpr {
    if let Some(value) = exponent.as_number() {
        let decremented = SymbolicExpr::rational(value - BigRational::one());
        return mul(
            mul(
                SymbolicExpr::rational(value.clone()),
                pow(base.clone(), decremented),
            ),
            d_base,
        );
    }

    mul(
        pow(base.clone(), exponent.clone()),
        add(
            mul(d_exponent, SymbolicExpr::call("ln", vec![base.clone()])),
            div(mul(exponent.clone(), d_base), base.clone()),
        ),
    )
}

fn differentiate_function(
    name: &str,
    args: &[SymbolicExpr],
    variable: &str,
) -> Result<SymbolicExpr, CasError> {
    if args.len() != 1 {
        return Err(CasError::UnsupportedOperation(format!(
            "derivative of {name}/{}",
            args.len()
        )));
    }

    let arg = args[0].clone();
    let d_arg = differentiate_inner(&arg, variable)?;
    let outer = match name {
        "sin" => SymbolicExpr::call("cos", vec![arg]),
        "cos" => neg(SymbolicExpr::call("sin", vec![arg])),
        "tan" => pow(
            SymbolicExpr::call("sec", vec![arg]),
            SymbolicExpr::integer(2),
        ),
        "exp" => SymbolicExpr::call("exp", vec![arg]),
        "ln" => div(SymbolicExpr::one(), arg),
        "sqrt" => div(
            SymbolicExpr::one(),
            mul(
                SymbolicExpr::integer(2),
                SymbolicExpr::call("sqrt", vec![arg]),
            ),
        ),
        _ => {
            return Err(CasError::UnsupportedOperation(format!(
                "derivative of function `{name}`"
            )));
        }
    };

    Ok(mul(outer, d_arg))
}

fn integrate_inner(expr: &SymbolicExpr, variable: &str) -> Result<SymbolicExpr, CasError> {
    match expr {
        SymbolicExpr::Number(value) => Ok(mul(
            SymbolicExpr::rational(value.clone()),
            SymbolicExpr::symbol(variable),
        )),
        SymbolicExpr::Symbol(name) if name == variable => Ok(div(
            pow(SymbolicExpr::symbol(variable), SymbolicExpr::integer(2)),
            SymbolicExpr::integer(2),
        )),
        SymbolicExpr::Symbol(_) => Ok(mul(expr.clone(), SymbolicExpr::symbol(variable))),
        SymbolicExpr::Unary {
            op: UnaryOp::Neg,
            rhs,
        } => Ok(neg(integrate_inner(rhs, variable)?)),
        SymbolicExpr::Unary {
            op: UnaryOp::Pos,
            rhs,
        } => integrate_inner(rhs, variable),
        SymbolicExpr::Binary { op, lhs, rhs } => integrate_binary(*op, lhs, rhs, variable),
        SymbolicExpr::FunctionCall { name, args } => integrate_function(name, args, variable),
        SymbolicExpr::Factorial { .. } => Err(CasError::UnsupportedOperation(
            "integral of factorial".to_owned(),
        )),
    }
}

fn integrate_binary(
    op: BinaryOp,
    lhs: &SymbolicExpr,
    rhs: &SymbolicExpr,
    variable: &str,
) -> Result<SymbolicExpr, CasError> {
    match op {
        BinaryOp::Add => Ok(add(
            integrate_inner(lhs, variable)?,
            integrate_inner(rhs, variable)?,
        )),
        BinaryOp::Sub => Ok(sub(
            integrate_inner(lhs, variable)?,
            integrate_inner(rhs, variable)?,
        )),
        BinaryOp::Mul => integrate_product(lhs, rhs, variable),
        BinaryOp::Div if !rhs.contains_symbol(variable) => {
            Ok(div(integrate_inner(lhs, variable)?, rhs.clone()))
        }
        BinaryOp::Pow => integrate_power(lhs, rhs, variable),
        _ => Err(CasError::UnsupportedOperation(
            "basic integral rule is not implemented".to_owned(),
        )),
    }
}

fn integrate_product(
    lhs: &SymbolicExpr,
    rhs: &SymbolicExpr,
    variable: &str,
) -> Result<SymbolicExpr, CasError> {
    if !lhs.contains_symbol(variable) {
        Ok(mul(lhs.clone(), integrate_inner(rhs, variable)?))
    } else if !rhs.contains_symbol(variable) {
        Ok(mul(rhs.clone(), integrate_inner(lhs, variable)?))
    } else {
        Err(CasError::UnsupportedOperation(
            "product integration requires advanced methods".to_owned(),
        ))
    }
}

fn integrate_power(
    lhs: &SymbolicExpr,
    rhs: &SymbolicExpr,
    variable: &str,
) -> Result<SymbolicExpr, CasError> {
    let SymbolicExpr::Symbol(name) = lhs else {
        return Err(CasError::UnsupportedOperation(
            "power integral only supports x^n".to_owned(),
        ));
    };
    if name != variable {
        return Ok(mul(
            pow(lhs.clone(), rhs.clone()),
            SymbolicExpr::symbol(variable),
        ));
    }

    let Some(power_value) = rhs.as_number().cloned() else {
        return Err(CasError::UnsupportedOperation(
            "power integral requires numeric exponent".to_owned(),
        ));
    };
    if !is_integer(&power_value) {
        return Err(CasError::UnsupportedOperation(
            "power integral requires integer exponent".to_owned(),
        ));
    }

    if approx_zero(&(power_value.clone() + num_rational::BigRational::one())) {
        Ok(SymbolicExpr::call(
            "ln",
            vec![SymbolicExpr::call(
                "abs",
                vec![SymbolicExpr::symbol(variable)],
            )],
        ))
    } else {
        let next_power = power_value.clone() + num_rational::BigRational::one();
        Ok(div(
            pow(
                SymbolicExpr::symbol(variable),
                SymbolicExpr::rational(next_power.clone()),
            ),
            SymbolicExpr::rational(next_power),
        ))
    }
}

fn integrate_function(
    name: &str,
    args: &[SymbolicExpr],
    variable: &str,
) -> Result<SymbolicExpr, CasError> {
    if args.len() != 1 || !matches!(&args[0], SymbolicExpr::Symbol(name) if name == variable) {
        return Err(CasError::UnsupportedOperation(format!(
            "basic integral of `{name}` only supports direct x argument"
        )));
    }

    Ok(match name {
        "sin" => neg(SymbolicExpr::call(
            "cos",
            vec![SymbolicExpr::symbol(variable)],
        )),
        "cos" => SymbolicExpr::call("sin", vec![SymbolicExpr::symbol(variable)]),
        "exp" => SymbolicExpr::call("exp", vec![SymbolicExpr::symbol(variable)]),
        _ => {
            return Err(CasError::UnsupportedOperation(format!(
                "integral of function `{name}`"
            )));
        }
    })
}

fn reject_obvious_zero_division(expr: &SymbolicExpr) -> Result<(), CasError> {
    match expr {
        SymbolicExpr::Binary {
            op: BinaryOp::Div,
            lhs,
            rhs,
        } => {
            reject_obvious_zero_division(lhs)?;
            reject_obvious_zero_division(rhs)?;
            require_nonzero(rhs)
        }
        SymbolicExpr::Binary { lhs, rhs, .. } => {
            reject_obvious_zero_division(lhs)?;
            reject_obvious_zero_division(rhs)
        }
        SymbolicExpr::Unary { rhs, .. } => reject_obvious_zero_division(rhs),
        SymbolicExpr::Factorial { value } => reject_obvious_zero_division(value),
        SymbolicExpr::FunctionCall { args, .. } => {
            for arg in args {
                reject_obvious_zero_division(arg)?;
            }
            Ok(())
        }
        SymbolicExpr::Number(_) | SymbolicExpr::Symbol(_) => Ok(()),
    }
}

/// Advanced integration attempts u-substitution, integration by parts, and other techniques.
fn integrate_advanced_inner(expr: &SymbolicExpr, variable: &str) -> Result<SymbolicExpr, CasError> {
    // First try basic integration
    if let Ok(result) = integrate_inner(expr, variable) {
        return Ok(simplify(&result));
    }

    // Try u-substitution for composed functions
    if let Ok(result) = try_u_substitution(expr, variable) {
        return Ok(simplify(&result));
    }

    // Try integration by parts for products
    if let Ok(result) = try_integration_by_parts(expr, variable) {
        return Ok(simplify(&result));
    }

    // Try partial fractions for rational functions
    if let Ok(result) = try_partial_fractions(expr, variable) {
        return Ok(simplify(&result));
    }

    // If all else fails, return the original error
    integrate_inner(expr, variable).map(|r| simplify(&r))
}

/// Detects and applies u-substitution for expressions like ∫sin(2x)dx or ∫x*e^(x^2)dx.
fn try_u_substitution(expr: &SymbolicExpr, variable: &str) -> Result<SymbolicExpr, CasError> {
    // Pattern: f(g(x)) * g'(x) => ∫f(u)du where u = g(x)

    // Check if expr is a product
    if let SymbolicExpr::Binary {
        op: graphcalc_ast::BinaryOp::Mul,
        lhs,
        rhs,
    } = expr
    {
        // Try u = lhs, check if rhs is derivative of lhs
        if let Ok(deriv_lhs) = differentiate_inner(lhs, variable)
            && simplified_equal(&deriv_lhs, rhs)
        {
            // We found: f'(g(x)) * g(x), integrate f'(g(x))
            if let Ok(antideriv) = integrate_inner(lhs, variable) {
                return Ok(antideriv);
            }
        }

        // Try u = rhs, check if lhs is derivative of rhs
        if let Ok(deriv_rhs) = differentiate_inner(rhs, variable)
            && simplified_equal(&deriv_rhs, lhs)
            && let Ok(antideriv) = integrate_inner(rhs, variable)
        {
            return Ok(antideriv);
        }
    }

    // Pattern: f(g(x)) where we can detect g(x) and f
    if let SymbolicExpr::FunctionCall { name, args } = expr
        && args.len() == 1
    {
        let arg = &args[0];
        if let Ok(d_arg) = differentiate_inner(arg, variable) {
            // Check if this is a standard form we can integrate
            if let Ok(basic_result) = integrate_basic_composition(name, arg, &d_arg) {
                return Ok(basic_result);
            }
        }
    }

    Err(CasError::UnsupportedOperation(
        "u-substitution not applicable".to_owned(),
    ))
}

/// Checks if two simplified expressions are equal.
fn simplified_equal(lhs: &SymbolicExpr, rhs: &SymbolicExpr) -> bool {
    let lhs_simplified = simplify(lhs);
    let rhs_simplified = simplify(rhs);
    lhs_simplified == rhs_simplified
}

/// Integrates composed functions like sin(u), exp(u), etc. after u-substitution.
fn integrate_basic_composition(
    function: &str,
    argument: &SymbolicExpr,
    d_argument: &SymbolicExpr,
) -> Result<SymbolicExpr, CasError> {
    // For ∫f(g(x))*g'(x)dx, we integrate as if it were ∫f(u)du
    let base_integral = match function {
        "sin" => neg(SymbolicExpr::call("cos", vec![argument.clone()])),
        "cos" => SymbolicExpr::call("sin", vec![argument.clone()]),
        "tan" => neg(SymbolicExpr::call(
            "ln",
            vec![SymbolicExpr::call(
                "abs",
                vec![SymbolicExpr::call("cos", vec![argument.clone()])],
            )],
        )),
        "exp" => SymbolicExpr::call("exp", vec![argument.clone()]),
        "ln" => sub(
            mul(
                argument.clone(),
                SymbolicExpr::call("ln", vec![argument.clone()]),
            ),
            argument.clone(),
        ),
        "sqrt" => mul(
            div(SymbolicExpr::integer(2), SymbolicExpr::integer(3)),
            pow(
                argument.clone(),
                div(SymbolicExpr::integer(3), SymbolicExpr::integer(2)),
            ),
        ),
        _ => {
            return Err(CasError::UnsupportedOperation(format!(
                "composition integral for {}",
                function
            )));
        }
    };

    // Multiply by the derivative of the inner function (chain rule compensation)
    // But only if d_argument is not 1
    if is_one(d_argument) {
        return Ok(base_integral);
    }

    // For more complex derivatives, we divide by the derivative (change of variables)
    Ok(div(base_integral, d_argument.clone()))
}

/// Attempts integration by parts: ∫u dv = u*v - ∫v du.
fn try_integration_by_parts(expr: &SymbolicExpr, variable: &str) -> Result<SymbolicExpr, CasError> {
    // Pattern: u * v' where we choose u and v'
    if let SymbolicExpr::Binary {
        op: graphcalc_ast::BinaryOp::Mul,
        lhs,
        rhs,
    } = expr
    {
        // Try u = lhs (polynomial/logarithm), dv = rhs
        if should_be_u(lhs)
            && rhs.contains_symbol(variable)
            && let (Ok(du), Ok(v)) = (
                differentiate_inner(lhs, variable),
                integrate_inner(rhs, variable),
            )
        {
            let uv = mul(lhs.as_ref().clone(), v.clone());
            let v_du = mul(v, du);
            if let Ok(integral_v_du) = integrate_inner(&v_du, variable) {
                return Ok(sub(uv, integral_v_du));
            }
        }

        // Try u = rhs, dv = lhs
        if should_be_u(rhs)
            && lhs.contains_symbol(variable)
            && let (Ok(du), Ok(v)) = (
                differentiate_inner(rhs, variable),
                integrate_inner(lhs, variable),
            )
        {
            let uv = mul(rhs.as_ref().clone(), v.clone());
            let v_du = mul(v, du);
            if let Ok(integral_v_du) = integrate_inner(&v_du, variable) {
                return Ok(sub(uv, integral_v_du));
            }
        }
    }

    Err(CasError::UnsupportedOperation(
        "integration by parts not applicable".to_owned(),
    ))
}

/// Determines if an expression should be chosen as 'u' in integration by parts.
/// Prefers: polynomials, logarithms, inverse trig, then everything else.
fn should_be_u(expr: &SymbolicExpr) -> bool {
    match expr {
        SymbolicExpr::Symbol(_) => true,
        SymbolicExpr::FunctionCall { name, .. } => {
            matches!(name.as_str(), "ln" | "log" | "asin" | "acos" | "atan")
        }
        SymbolicExpr::Binary { .. } => true,
        _ => false,
    }
}

/// Attempts integration via partial fraction decomposition for rational functions.
fn try_partial_fractions(expr: &SymbolicExpr, variable: &str) -> Result<SymbolicExpr, CasError> {
    // Pattern: P(x)/Q(x) where P and Q are polynomials
    if let SymbolicExpr::Binary {
        op: graphcalc_ast::BinaryOp::Div,
        lhs,
        rhs,
    } = expr
    {
        // Try to decompose into simpler fractions
        // For now, handle simple cases like 1/(ax+b)
        if is_one(lhs) {
            return handle_simple_rational(rhs, variable);
        }
    }

    Err(CasError::UnsupportedOperation(
        "partial fractions not applicable".to_owned(),
    ))
}

/// Handles ∫1/(ax+b)dx = (1/a)*ln|ax+b| + C.
fn handle_simple_rational(
    denominator: &SymbolicExpr,
    variable: &str,
) -> Result<SymbolicExpr, CasError> {
    if let SymbolicExpr::Binary {
        op: graphcalc_ast::BinaryOp::Mul,
        lhs: coeff,
        rhs: sym,
    } = denominator
        && coeff.as_number().is_some()
        && matches!(sym.as_ref(), SymbolicExpr::Symbol(name) if name == variable)
    {
        return Ok(div(
            SymbolicExpr::call(
                "ln",
                vec![SymbolicExpr::call("abs", vec![denominator.clone()])],
            ),
            coeff.as_ref().clone(),
        ));
    }

    if let SymbolicExpr::Binary {
        op: graphcalc_ast::BinaryOp::Add,
        lhs,
        rhs: _,
    } = denominator
        && let SymbolicExpr::Binary {
            op: graphcalc_ast::BinaryOp::Mul,
            lhs: coeff,
            rhs: sym,
        } = lhs.as_ref()
        && coeff.as_number().is_some()
        && matches!(sym.as_ref(), SymbolicExpr::Symbol(name) if name == variable)
    {
        return Ok(div(
            SymbolicExpr::call(
                "ln",
                vec![SymbolicExpr::call("abs", vec![denominator.clone()])],
            ),
            coeff.as_ref().clone(),
        ));
    }

    Err(CasError::UnsupportedOperation(
        "simple rational integral not matched".to_owned(),
    ))
}

fn factorial(n: usize) -> BigInt {
    let mut product = BigInt::one();
    for value in 2..=n {
        product *= BigInt::from(value);
    }
    product
}
