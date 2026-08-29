use std::collections::HashMap;

use graphcalc_ast::{BinaryOp, UnaryOp};

use crate::expr::{
    CasError, SymbolicExpr, add, approx_zero, binary, div, is_one, is_zero, mul, neg, pow, sub,
    unary,
};

/// Simplifies a symbolic expression using algebraic identities and constant folding.
///
/// # Examples
///
/// ```
/// use graphcalc_ast::Expr;
/// use graphcalc_cas::{simplify, SymbolicExpr};
///
/// let expr = SymbolicExpr::try_from(&Expr::Variable("x".to_owned())).unwrap();
/// assert_eq!(simplify(&expr).to_string(), "x");
/// ```
#[must_use]
pub fn simplify(expr: &SymbolicExpr) -> SymbolicExpr {
    match expr {
        SymbolicExpr::Number(value) => SymbolicExpr::rational(value.clone()),
        SymbolicExpr::Symbol(name) => SymbolicExpr::symbol(name.clone()),
        SymbolicExpr::Unary { op, rhs } => simplify_unary(*op, simplify(rhs)),
        SymbolicExpr::Binary { op, lhs, rhs } => simplify_binary(*op, simplify(lhs), simplify(rhs)),
        SymbolicExpr::Factorial { value } => simplify_factorial(simplify(value)),
        SymbolicExpr::FunctionCall { name, args } => simplify_function(
            name,
            args.iter().map(simplify).collect::<Vec<SymbolicExpr>>(),
        ),
    }
}

/// Expands products over sums and then simplifies the result.
///
/// # Examples
///
/// ```
/// use graphcalc_cas::{expand, SymbolicExpr};
///
/// let x = SymbolicExpr::symbol("x");
/// let expr = graphcalc_cas::simplify(&x);
/// assert_eq!(expand(&expr).to_string(), "x");
/// ```
#[must_use]
pub fn expand(expr: &SymbolicExpr) -> SymbolicExpr {
    simplify(&expand_inner(expr))
}

/// Substitutes symbols according to `substitutions` and simplifies the result.
///
/// # Examples
///
/// ```
/// use std::collections::HashMap;
/// use graphcalc_cas::{substitute, SymbolicExpr};
///
/// let mut substitutions = HashMap::new();
/// substitutions.insert("x".to_owned(), SymbolicExpr::number(2.0));
/// assert_eq!(substitute(&SymbolicExpr::symbol("x"), &substitutions).to_string(), "2");
/// ```
#[must_use]
pub fn substitute(
    expr: &SymbolicExpr,
    substitutions: &HashMap<String, SymbolicExpr>,
) -> SymbolicExpr {
    simplify(&substitute_inner(expr, substitutions))
}

pub(crate) fn require_nonzero(expr: &SymbolicExpr) -> Result<(), CasError> {
    if is_zero(expr) {
        Err(CasError::DivisionByZero)
    } else {
        Ok(())
    }
}

fn simplify_unary(op: UnaryOp, rhs: SymbolicExpr) -> SymbolicExpr {
    match (op, rhs) {
        (UnaryOp::Pos, rhs) => rhs,
        (UnaryOp::Neg, SymbolicExpr::Number(value)) => SymbolicExpr::rational(-value.clone()),
        (
            UnaryOp::Neg,
            SymbolicExpr::Unary {
                op: UnaryOp::Neg,
                rhs,
            },
        ) => *rhs,
        (op, rhs) => unary(op, rhs),
    }
}

fn simplify_binary(op: BinaryOp, lhs: SymbolicExpr, rhs: SymbolicExpr) -> SymbolicExpr {
    if let (Some(lhs_value), Some(rhs_value)) = (lhs.as_number(), rhs.as_number())
        && let Some(value) = fold_binary(op, lhs_value, rhs_value)
    {
        return SymbolicExpr::rational(value);
    }

    match op {
        BinaryOp::Add => simplify_add(lhs, rhs),
        BinaryOp::Sub => simplify_sub(lhs, rhs),
        BinaryOp::Mul => simplify_mul(lhs, rhs),
        BinaryOp::Div => simplify_div(lhs, rhs),
        BinaryOp::Pow => simplify_pow(lhs, rhs),
        BinaryOp::Rem => binary(op, lhs, rhs),
    }
}

fn simplify_add(lhs: SymbolicExpr, rhs: SymbolicExpr) -> SymbolicExpr {
    if is_zero(&lhs) {
        rhs
    } else if is_zero(&rhs) {
        lhs
    } else if lhs == rhs {
        simplify(&mul(SymbolicExpr::number(2.0), lhs))
    } else if let Some(value) = cancel_additive_terms(&lhs, &rhs) {
        value
    } else {
        add(lhs, rhs)
    }
}

fn simplify_sub(lhs: SymbolicExpr, rhs: SymbolicExpr) -> SymbolicExpr {
    if is_zero(&rhs) {
        lhs
    } else if lhs == rhs {
        SymbolicExpr::number(0.0)
    } else if is_zero(&lhs) {
        neg(rhs)
    } else {
        sub(lhs, rhs)
    }
}

fn simplify_mul(lhs: SymbolicExpr, rhs: SymbolicExpr) -> SymbolicExpr {
    if is_zero(&lhs) || is_zero(&rhs) {
        SymbolicExpr::number(0.0)
    } else if is_one(&lhs) {
        rhs
    } else if is_one(&rhs) {
        lhs
    } else if lhs
        .as_f64()
        .is_some_and(|value| (value + 1.0).abs() <= 1e-12)
    {
        neg(rhs)
    } else if rhs
        .as_f64()
        .is_some_and(|value| (value + 1.0).abs() <= 1e-12)
    {
        neg(lhs)
    } else if lhs == rhs {
        pow(lhs, SymbolicExpr::number(2.0))
    } else if let Some(value) = fold_scaled_quotient(&lhs, &rhs) {
        value
    } else if let Some(value) = fold_scaled_quotient(&rhs, &lhs) {
        value
    } else {
        mul(lhs, rhs)
    }
}

fn simplify_div(lhs: SymbolicExpr, rhs: SymbolicExpr) -> SymbolicExpr {
    if is_zero(&lhs) && !is_zero(&rhs) {
        SymbolicExpr::number(0.0)
    } else if is_one(&rhs) {
        lhs
    } else if lhs == rhs {
        SymbolicExpr::number(1.0)
    } else {
        div(lhs, rhs)
    }
}

fn simplify_pow(lhs: SymbolicExpr, rhs: SymbolicExpr) -> SymbolicExpr {
    if is_zero(&rhs) {
        SymbolicExpr::number(1.0)
    } else if is_one(&rhs) {
        lhs
    } else if is_one(&lhs) {
        SymbolicExpr::number(1.0)
    } else if is_zero(&lhs) && rhs.as_f64().is_some_and(|value| value > 0.0) {
        SymbolicExpr::number(0.0)
    } else {
        pow(lhs, rhs)
    }
}

fn cancel_additive_terms(lhs: &SymbolicExpr, rhs: &SymbolicExpr) -> Option<SymbolicExpr> {
    match (lhs, rhs) {
        (
            SymbolicExpr::Binary {
                op: BinaryOp::Sub,
                lhs: a,
                rhs: b,
            },
            rhs,
        ) if b.as_ref() == rhs => Some(*a.clone()),
        (
            lhs,
            SymbolicExpr::Binary {
                op: BinaryOp::Sub,
                lhs: a,
                rhs: b,
            },
        ) if lhs == b.as_ref() => Some(*a.clone()),
        (
            SymbolicExpr::Binary {
                op: BinaryOp::Sub,
                lhs: a,
                rhs: b,
            },
            SymbolicExpr::Binary {
                op: BinaryOp::Sub,
                lhs: c,
                rhs: d,
            },
        ) if b.as_ref() == c.as_ref() => Some(simplify(&sub(*a.clone(), *d.clone()))),
        (
            SymbolicExpr::Binary {
                op: BinaryOp::Sub,
                lhs: a,
                rhs: b,
            },
            SymbolicExpr::Binary {
                op: BinaryOp::Sub,
                lhs: c,
                rhs: d,
            },
        ) if a.as_ref() == d.as_ref() => Some(simplify(&sub(*c.clone(), *b.clone()))),
        (
            SymbolicExpr::Unary {
                op: UnaryOp::Neg,
                rhs: a,
            },
            rhs,
        ) if a.as_ref() == rhs => Some(SymbolicExpr::number(0.0)),
        (
            lhs,
            SymbolicExpr::Unary {
                op: UnaryOp::Neg,
                rhs: b,
            },
        ) if lhs == b.as_ref() => Some(SymbolicExpr::number(0.0)),
        _ => None,
    }
}

fn fold_scaled_quotient(scale: &SymbolicExpr, quotient: &SymbolicExpr) -> Option<SymbolicExpr> {
    let scale = scale.as_number()?.clone();
    let SymbolicExpr::Binary {
        op: BinaryOp::Div,
        lhs,
        rhs,
    } = quotient
    else {
        return None;
    };
    let denominator = rhs.as_number()?.clone();
    if approx_zero(&denominator) {
        return None;
    }
    let result_scale = scale / denominator;
    Some(simplify(&mul(
        SymbolicExpr::rational(result_scale),
        *lhs.clone(),
    )))
}

fn simplify_factorial(value: SymbolicExpr) -> SymbolicExpr {
    if let Some(number) = value.as_f64()
        && (0.0..=170.0).contains(&number)
        && (number - number.round()).abs() <= 1e-12
    {
        let n = number.round() as u64;
        let result = (1..=n).fold(1.0_f64, |acc, item| acc * item as f64);
        return SymbolicExpr::number(result);
    }
    SymbolicExpr::Factorial {
        value: value.boxed(),
    }
}

fn simplify_function(name: &str, args: Vec<SymbolicExpr>) -> SymbolicExpr {
    if args.len() == 1
        && let Some(value) = args[0].as_f64()
        && let Some(result) = fold_unary_function(name, value)
    {
        return SymbolicExpr::number(result);
    }

    if name == "ln" && args.first().is_some_and(is_one) {
        return SymbolicExpr::number(0.0);
    }

    SymbolicExpr::call(name.to_owned(), args)
}

fn fold_binary(
    op: BinaryOp,
    lhs: &num_rational::BigRational,
    rhs: &num_rational::BigRational,
) -> Option<num_rational::BigRational> {
    use num_traits::ToPrimitive;
    use num_traits::Zero;
    match op {
        BinaryOp::Add => Some(lhs + rhs),
        BinaryOp::Sub => Some(lhs - rhs),
        BinaryOp::Mul => Some(lhs * rhs),
        BinaryOp::Div if !rhs.is_zero() => Some(lhs / rhs),
        BinaryOp::Rem if !rhs.is_zero() => {
            // Use floating-point rem_euclid fallback
            let l = lhs.to_f64()?;
            let r = rhs.to_f64()?;
            let result = l.rem_euclid(r);
            if !result.is_finite() {
                return None;
            }
            num_rational::BigRational::from_float(result)
        }
        BinaryOp::Pow => {
            // Only exact for integer exponents
            if rhs.is_integer() {
                let exp = rhs.numer().to_i32()?;
                if exp >= 0 {
                    Some(lhs.pow(exp))
                } else {
                    if lhs.is_zero() {
                        return None;
                    }
                    Some(lhs.pow(exp))
                }
            } else {
                // Irrational result: fall back to float
                let l = lhs.to_f64()?;
                let r = rhs.to_f64()?;
                let result = l.powf(r);
                if !result.is_finite() {
                    return None;
                }
                num_rational::BigRational::from_float(result)
            }
        }
        BinaryOp::Div | BinaryOp::Rem => None,
    }
}

fn fold_unary_function(name: &str, value: f64) -> Option<f64> {
    let result = match name {
        "sin" => value.sin(),
        "cos" => value.cos(),
        "tan" => value.tan(),
        "sinh" => value.sinh(),
        "cosh" => value.cosh(),
        "tanh" => value.tanh(),
        "ln" if value > 0.0 => value.ln(),
        "log" if value > 0.0 => value.log10(),
        "exp" => value.exp(),
        "sqrt" if value >= 0.0 => value.sqrt(),
        "cbrt" => value.cbrt(),
        "abs" => value.abs(),
        _ => return None,
    };
    result
        .is_finite()
        .then_some(if result == -0.0 { 0.0 } else { result })
}

fn expand_inner(expr: &SymbolicExpr) -> SymbolicExpr {
    match expr {
        SymbolicExpr::Binary {
            op: BinaryOp::Mul,
            lhs,
            rhs,
        } => expand_product(expand_inner(lhs), expand_inner(rhs)),
        SymbolicExpr::Binary { op, lhs, rhs } => binary(*op, expand_inner(lhs), expand_inner(rhs)),
        SymbolicExpr::Unary { op, rhs } => unary(*op, expand_inner(rhs)),
        SymbolicExpr::Factorial { value } => SymbolicExpr::Factorial {
            value: expand_inner(value).boxed(),
        },
        SymbolicExpr::FunctionCall { name, args } => SymbolicExpr::call(
            name.clone(),
            args.iter().map(expand_inner).collect::<Vec<_>>(),
        ),
        SymbolicExpr::Number(_) | SymbolicExpr::Symbol(_) => expr.clone(),
    }
}

fn expand_product(lhs: SymbolicExpr, rhs: SymbolicExpr) -> SymbolicExpr {
    match (lhs, rhs) {
        (
            SymbolicExpr::Binary {
                op: BinaryOp::Add,
                lhs: a,
                rhs: b,
            },
            rhs,
        ) => add(expand_product(*a, rhs.clone()), expand_product(*b, rhs)),
        (
            SymbolicExpr::Binary {
                op: BinaryOp::Sub,
                lhs: a,
                rhs: b,
            },
            rhs,
        ) => sub(expand_product(*a, rhs.clone()), expand_product(*b, rhs)),
        (
            lhs,
            SymbolicExpr::Binary {
                op: BinaryOp::Add,
                lhs: a,
                rhs: b,
            },
        ) => add(expand_product(lhs.clone(), *a), expand_product(lhs, *b)),
        (
            lhs,
            SymbolicExpr::Binary {
                op: BinaryOp::Sub,
                lhs: a,
                rhs: b,
            },
        ) => sub(expand_product(lhs.clone(), *a), expand_product(lhs, *b)),
        (lhs, rhs) => mul(lhs, rhs),
    }
}

fn substitute_inner(
    expr: &SymbolicExpr,
    substitutions: &HashMap<String, SymbolicExpr>,
) -> SymbolicExpr {
    match expr {
        SymbolicExpr::Number(_) => expr.clone(),
        SymbolicExpr::Symbol(name) => substitutions
            .get(name)
            .cloned()
            .unwrap_or_else(|| SymbolicExpr::symbol(name.clone())),
        SymbolicExpr::Unary { op, rhs } => unary(*op, substitute_inner(rhs, substitutions)),
        SymbolicExpr::Binary { op, lhs, rhs } => binary(
            *op,
            substitute_inner(lhs, substitutions),
            substitute_inner(rhs, substitutions),
        ),
        SymbolicExpr::Factorial { value } => SymbolicExpr::Factorial {
            value: substitute_inner(value, substitutions).boxed(),
        },
        SymbolicExpr::FunctionCall { name, args } => SymbolicExpr::call(
            name.clone(),
            args.iter()
                .map(|arg| substitute_inner(arg, substitutions))
                .collect(),
        ),
    }
}
