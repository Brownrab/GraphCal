use std::collections::BTreeMap;

use graphcalc_ast::BinaryOp;

use crate::expr::{CasError, SymbolicExpr, add, approx_zero, is_integer, mul, pow, sub};
use crate::simplify::{expand, simplify};

/// A sparse univariate polynomial with `f64` coefficients.
#[derive(Debug, Clone, PartialEq)]
pub struct Polynomial {
    coefficients: BTreeMap<usize, f64>,
}

impl Polynomial {
    /// Converts a symbolic expression into a polynomial in `variable`.
    ///
    /// # Errors
    ///
    /// Returns an error if the expression is not polynomial in `variable`.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_cas::{Polynomial, SymbolicExpr};
    ///
    /// let poly = Polynomial::from_expression(&SymbolicExpr::symbol("x"), "x").unwrap();
    /// assert_eq!(poly.degree(), Some(1));
    /// ```
    pub fn from_expression(expr: &SymbolicExpr, variable: &str) -> Result<Self, CasError> {
        let mut polynomial = polynomial_from_expr(&expand(expr), variable)?;
        polynomial.trim();
        Ok(polynomial)
    }

    /// Returns the polynomial degree, or `None` for the zero polynomial.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_cas::Polynomial;
    ///
    /// assert_eq!(Polynomial::zero().degree(), None);
    /// ```
    #[must_use]
    pub fn degree(&self) -> Option<usize> {
        self.coefficients
            .iter()
            .rev()
            .find_map(|(degree, coefficient)| (!approx_zero(*coefficient)).then_some(*degree))
    }

    /// Creates the zero polynomial.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_cas::Polynomial;
    ///
    /// assert!(Polynomial::zero().coefficients().is_empty());
    /// ```
    #[must_use]
    pub fn zero() -> Self {
        Self {
            coefficients: BTreeMap::new(),
        }
    }

    /// Returns sparse polynomial coefficients by degree.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_cas::Polynomial;
    ///
    /// assert!(Polynomial::zero().coefficients().is_empty());
    /// ```
    #[must_use]
    pub fn coefficients(&self) -> &BTreeMap<usize, f64> {
        &self.coefficients
    }

    fn constant(value: f64) -> Self {
        if approx_zero(value) {
            Self::zero()
        } else {
            Self {
                coefficients: BTreeMap::from([(0, value)]),
            }
        }
    }

    fn variable() -> Self {
        Self {
            coefficients: BTreeMap::from([(1, 1.0)]),
        }
    }

    fn coefficient(&self, degree: usize) -> f64 {
        self.coefficients.get(&degree).copied().unwrap_or(0.0)
    }

    fn add(&self, rhs: &Self) -> Self {
        let mut result = self.clone();
        for (degree, coefficient) in &rhs.coefficients {
            *result.coefficients.entry(*degree).or_insert(0.0) += coefficient;
        }
        result.trim();
        result
    }

    fn sub(&self, rhs: &Self) -> Self {
        let mut result = self.clone();
        for (degree, coefficient) in &rhs.coefficients {
            *result.coefficients.entry(*degree).or_insert(0.0) -= coefficient;
        }
        result.trim();
        result
    }

    fn mul(&self, rhs: &Self) -> Self {
        let mut coefficients = BTreeMap::new();
        for (lhs_degree, lhs_coeff) in &self.coefficients {
            for (rhs_degree, rhs_coeff) in &rhs.coefficients {
                *coefficients.entry(lhs_degree + rhs_degree).or_insert(0.0) +=
                    lhs_coeff * rhs_coeff;
            }
        }
        let mut result = Self { coefficients };
        result.trim();
        result
    }

    fn scale(&self, factor: f64) -> Self {
        let mut result = self.clone();
        for coefficient in result.coefficients.values_mut() {
            *coefficient *= factor;
        }
        result.trim();
        result
    }

    fn pow(&self, exponent: usize) -> Self {
        let mut result = Self::constant(1.0);
        for _ in 0..exponent {
            result = result.mul(self);
        }
        result
    }

    fn trim(&mut self) {
        self.coefficients
            .retain(|_, coefficient| !approx_zero(*coefficient));
    }

    fn to_expression(&self, variable: &str) -> SymbolicExpr {
        let Some(degree) = self.degree() else {
            return SymbolicExpr::number(0.0);
        };

        let mut result = SymbolicExpr::number(0.0);
        for power_value in (0..=degree).rev() {
            let coefficient = self.coefficient(power_value);
            if approx_zero(coefficient) {
                continue;
            }

            let term = polynomial_term(coefficient, power_value, variable);
            result = add(result, term);
        }
        simplify(&result)
    }
}

/// Collects polynomial terms in descending degree order.
///
/// # Errors
///
/// Returns an error if `expr` is not polynomial in `variable`.
///
/// # Examples
///
/// ```
/// use graphcalc_cas::{collect_polynomial, SymbolicExpr};
///
/// let expr = SymbolicExpr::symbol("x");
/// assert_eq!(collect_polynomial(&expr, "x").unwrap().to_string(), "x");
/// ```
pub fn collect_polynomial(expr: &SymbolicExpr, variable: &str) -> Result<SymbolicExpr, CasError> {
    Ok(Polynomial::from_expression(expr, variable)?.to_expression(variable))
}

/// Solves a linear or quadratic polynomial equation `expr = 0`.
///
/// # Errors
///
/// Returns an error for non-polynomial expressions or degrees above two.
///
/// # Examples
///
/// ```
/// use graphcalc_cas::{solve_polynomial_zero, SymbolicExpr};
///
/// let roots = solve_polynomial_zero(&SymbolicExpr::symbol("x"), "x").unwrap();
/// assert_eq!(roots, vec![0.0]);
/// ```
pub fn solve_polynomial_zero(expr: &SymbolicExpr, variable: &str) -> Result<Vec<f64>, CasError> {
    let polynomial = Polynomial::from_expression(expr, variable)?;
    let roots = match polynomial.degree() {
        None | Some(0) => Vec::new(),
        Some(1) => vec![-polynomial.coefficient(0) / polynomial.coefficient(1)],
        Some(2) => solve_quadratic(&polynomial)?,
        Some(degree) => {
            return Err(CasError::UnsupportedOperation(format!(
                "polynomial solving implemented up to degree 2, found degree {degree}"
            )));
        }
    };
    Ok(roots.into_iter().map(normalize_root).collect())
}

/// Factors a linear or real-root quadratic polynomial.
///
/// # Errors
///
/// Returns an error for non-polynomial expressions or unsupported degrees.
///
/// # Examples
///
/// ```
/// use graphcalc_cas::{factor_polynomial, SymbolicExpr};
///
/// let expr = SymbolicExpr::symbol("x");
/// assert_eq!(factor_polynomial(&expr, "x").unwrap().to_string(), "x");
/// ```
pub fn factor_polynomial(expr: &SymbolicExpr, variable: &str) -> Result<SymbolicExpr, CasError> {
    let polynomial = Polynomial::from_expression(expr, variable)?;
    let Some(degree) = polynomial.degree() else {
        return Ok(SymbolicExpr::number(0.0));
    };

    if degree == 0 {
        return Ok(SymbolicExpr::number(polynomial.coefficient(0)));
    }

    let leading = polynomial.coefficient(degree);
    let roots = solve_polynomial_zero(expr, variable)?;
    if roots.is_empty() {
        return Ok(polynomial.to_expression(variable));
    }

    let mut result = if (leading - 1.0).abs() <= 1e-12 {
        SymbolicExpr::number(1.0)
    } else {
        SymbolicExpr::number(leading)
    };

    for root in roots {
        result = mul(
            result,
            sub(SymbolicExpr::symbol(variable), SymbolicExpr::number(root)),
        );
    }

    Ok(simplify(&result))
}

fn polynomial_from_expr(expr: &SymbolicExpr, variable: &str) -> Result<Polynomial, CasError> {
    match expr {
        SymbolicExpr::Number(value) => Ok(Polynomial::constant(*value)),
        SymbolicExpr::Symbol(name) if name == variable => Ok(Polynomial::variable()),
        SymbolicExpr::Symbol(_) => Err(CasError::NotPolynomial(variable.to_owned())),
        SymbolicExpr::Unary {
            op: graphcalc_ast::UnaryOp::Pos,
            rhs,
        } => polynomial_from_expr(rhs, variable),
        SymbolicExpr::Unary {
            op: graphcalc_ast::UnaryOp::Neg,
            rhs,
        } => Ok(polynomial_from_expr(rhs, variable)?.scale(-1.0)),
        SymbolicExpr::Binary { op, lhs, rhs } => polynomial_from_binary(*op, lhs, rhs, variable),
        SymbolicExpr::Factorial { .. } | SymbolicExpr::FunctionCall { .. } => {
            Err(CasError::NotPolynomial(variable.to_owned()))
        }
    }
}

fn polynomial_from_binary(
    op: BinaryOp,
    lhs: &SymbolicExpr,
    rhs: &SymbolicExpr,
    variable: &str,
) -> Result<Polynomial, CasError> {
    match op {
        BinaryOp::Add => {
            Ok(polynomial_from_expr(lhs, variable)?.add(&polynomial_from_expr(rhs, variable)?))
        }
        BinaryOp::Sub => {
            Ok(polynomial_from_expr(lhs, variable)?.sub(&polynomial_from_expr(rhs, variable)?))
        }
        BinaryOp::Mul => {
            Ok(polynomial_from_expr(lhs, variable)?.mul(&polynomial_from_expr(rhs, variable)?))
        }
        BinaryOp::Div => {
            let denominator = polynomial_from_expr(rhs, variable)?;
            if denominator.degree().is_some_and(|degree| degree > 0) {
                return Err(CasError::NotPolynomial(variable.to_owned()));
            }
            let divisor = denominator.coefficient(0);
            if approx_zero(divisor) {
                return Err(CasError::DivisionByZero);
            }
            Ok(polynomial_from_expr(lhs, variable)?.scale(1.0 / divisor))
        }
        BinaryOp::Pow => {
            let Some(exponent) = rhs.as_number() else {
                return Err(CasError::NotPolynomial(variable.to_owned()));
            };
            if exponent < 0.0 || !is_integer(exponent) {
                return Err(CasError::NotPolynomial(variable.to_owned()));
            }
            Ok(polynomial_from_expr(lhs, variable)?.pow(exponent.round() as usize))
        }
        BinaryOp::Rem => Err(CasError::NotPolynomial(variable.to_owned())),
    }
}

fn polynomial_term(coefficient: f64, degree: usize, variable: &str) -> SymbolicExpr {
    if degree == 0 {
        return SymbolicExpr::number(coefficient);
    }

    let variable_expr = if degree == 1 {
        SymbolicExpr::symbol(variable)
    } else {
        pow(
            SymbolicExpr::symbol(variable),
            SymbolicExpr::number(degree as f64),
        )
    };

    if (coefficient - 1.0).abs() <= 1e-12 {
        variable_expr
    } else if (coefficient + 1.0).abs() <= 1e-12 {
        sub(SymbolicExpr::number(0.0), variable_expr)
    } else {
        mul(SymbolicExpr::number(coefficient), variable_expr)
    }
}

fn solve_quadratic(polynomial: &Polynomial) -> Result<Vec<f64>, CasError> {
    let a = polynomial.coefficient(2);
    let b = polynomial.coefficient(1);
    let c = polynomial.coefficient(0);
    let discriminant = b * b - 4.0 * a * c;

    if discriminant < -1e-12 {
        return Ok(Vec::new());
    }
    if approx_zero(discriminant) {
        return Ok(vec![-b / (2.0 * a)]);
    }

    let sqrt_discriminant = discriminant.sqrt();
    let mut roots = vec![
        (-b - sqrt_discriminant) / (2.0 * a),
        (-b + sqrt_discriminant) / (2.0 * a),
    ];
    roots.sort_by(f64::total_cmp);
    Ok(roots)
}

fn normalize_root(value: f64) -> f64 {
    if approx_zero(value) { 0.0 } else { value }
}
