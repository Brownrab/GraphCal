use std::collections::HashMap;

use graphcalc_ast::{BinaryOp, UnaryOp};

use crate::expr::{CasError, SymbolicExpr, add, div, is_integer, mul, neg, pow, sub};
use crate::simplify::{require_nonzero, simplify, substitute};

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
/// let result = limit(&SymbolicExpr::symbol("x"), "x", 2.0).unwrap();
/// assert_eq!(result.to_string(), "2");
/// ```
pub fn limit(expr: &SymbolicExpr, variable: &str, point: f64) -> Result<SymbolicExpr, CasError> {
    let mut substitutions = HashMap::new();
    substitutions.insert(variable.to_owned(), SymbolicExpr::number(point));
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
/// let series = taylor_series(&SymbolicExpr::call("exp", vec![SymbolicExpr::symbol("x")]), "x", 0.0, 2).unwrap();
/// assert_eq!(series.to_string(), "1 + x + 0.5*x^2");
/// ```
pub fn taylor_series(
    expr: &SymbolicExpr,
    variable: &str,
    about: f64,
    order: usize,
) -> Result<SymbolicExpr, CasError> {
    if order > MAX_TAYLOR_ORDER {
        return Err(CasError::UnsupportedOperation(format!(
            "Taylor series order above {MAX_TAYLOR_ORDER} is not supported"
        )));
    }

    let mut derivative = expr.clone();
    let mut result = SymbolicExpr::number(0.0);

    for n in 0..=order {
        let value_at_about = limit(&derivative, variable, about)?;
        let coefficient = div(value_at_about, SymbolicExpr::number(factorial(n)));
        let term = if n == 0 {
            coefficient
        } else {
            let offset = simplify(&sub(
                SymbolicExpr::symbol(variable),
                SymbolicExpr::number(about),
            ));
            let power = if n == 1 {
                offset
            } else {
                pow(offset, SymbolicExpr::number(n as f64))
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
        SymbolicExpr::Number(_) => Ok(SymbolicExpr::number(0.0)),
        SymbolicExpr::Symbol(name) => Ok(SymbolicExpr::number(if name == variable {
            1.0
        } else {
            0.0
        })),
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
            pow(rhs.clone(), SymbolicExpr::number(2.0)),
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
        return mul(
            mul(
                SymbolicExpr::number(value),
                pow(base.clone(), SymbolicExpr::number(value - 1.0)),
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
            SymbolicExpr::number(2.0),
        ),
        "exp" => SymbolicExpr::call("exp", vec![arg]),
        "ln" => div(SymbolicExpr::number(1.0), arg),
        "sqrt" => div(
            SymbolicExpr::number(1.0),
            mul(
                SymbolicExpr::number(2.0),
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
            SymbolicExpr::number(*value),
            SymbolicExpr::symbol(variable),
        )),
        SymbolicExpr::Symbol(name) if name == variable => Ok(div(
            pow(SymbolicExpr::symbol(variable), SymbolicExpr::number(2.0)),
            SymbolicExpr::number(2.0),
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

    let Some(power_value) = rhs.as_number() else {
        return Err(CasError::UnsupportedOperation(
            "power integral requires numeric exponent".to_owned(),
        ));
    };
    if !is_integer(power_value) {
        return Err(CasError::UnsupportedOperation(
            "power integral requires integer exponent".to_owned(),
        ));
    }

    if (power_value + 1.0).abs() <= 1e-12 {
        Ok(SymbolicExpr::call(
            "ln",
            vec![SymbolicExpr::call(
                "abs",
                vec![SymbolicExpr::symbol(variable)],
            )],
        ))
    } else {
        let next_power = power_value + 1.0;
        Ok(div(
            pow(
                SymbolicExpr::symbol(variable),
                SymbolicExpr::number(next_power),
            ),
            SymbolicExpr::number(next_power),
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

fn factorial(n: usize) -> f64 {
    (1..=n).fold(1.0, |acc, value| acc * value as f64)
}
