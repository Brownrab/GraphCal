use std::fmt;

use graphcalc_ast::{BinaryOp, Expr, UnaryOp};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Error returned by symbolic operations.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum CasError {
    /// The source AST contains a construct the CAS layer does not accept.
    #[error("unsupported symbolic expression: {0}")]
    UnsupportedExpression(String),
    /// The requested operation is outside the implemented symbolic subset.
    #[error("unsupported symbolic operation: {0}")]
    UnsupportedOperation(String),
    /// A polynomial operation was requested for a non-polynomial expression.
    #[error("expression is not a polynomial in `{0}`")]
    NotPolynomial(String),
    /// Division by a symbolic zero was detected.
    #[error("division by zero")]
    DivisionByZero,
}

/// A symbolic expression tree.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SymbolicExpr {
    /// A real numeric literal retained as a symbolic atom.
    Number(f64),
    /// A symbolic variable.
    Symbol(String),
    /// A unary expression.
    Unary {
        /// Unary operator.
        op: UnaryOp,
        /// Operand.
        rhs: Box<SymbolicExpr>,
    },
    /// A binary expression.
    Binary {
        /// Binary operator.
        op: BinaryOp,
        /// Left operand.
        lhs: Box<SymbolicExpr>,
        /// Right operand.
        rhs: Box<SymbolicExpr>,
    },
    /// A postfix factorial expression.
    Factorial {
        /// Operand.
        value: Box<SymbolicExpr>,
    },
    /// A symbolic function call.
    FunctionCall {
        /// Function name.
        name: String,
        /// Function arguments.
        args: Vec<SymbolicExpr>,
    },
}

impl SymbolicExpr {
    /// Creates a symbolic number.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_cas::SymbolicExpr;
    ///
    /// assert_eq!(SymbolicExpr::number(2.0).to_string(), "2");
    /// ```
    #[must_use]
    pub fn number(value: f64) -> Self {
        Self::Number(normalize_zero(value))
    }

    /// Creates a symbolic variable.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_cas::SymbolicExpr;
    ///
    /// assert_eq!(SymbolicExpr::symbol("x").to_string(), "x");
    /// ```
    #[must_use]
    pub fn symbol(name: impl Into<String>) -> Self {
        Self::Symbol(name.into())
    }

    /// Creates a symbolic function call.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_cas::SymbolicExpr;
    ///
    /// let expr = SymbolicExpr::call("sin", vec![SymbolicExpr::symbol("x")]);
    /// assert_eq!(expr.to_string(), "sin(x)");
    /// ```
    #[must_use]
    pub fn call(name: impl Into<String>, args: Vec<Self>) -> Self {
        Self::FunctionCall {
            name: name.into(),
            args,
        }
    }

    /// Creates a boxed symbolic expression.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_cas::SymbolicExpr;
    ///
    /// let expr = SymbolicExpr::number(1.0).boxed();
    /// assert_eq!(expr.to_string(), "1");
    /// ```
    #[must_use]
    pub fn boxed(self) -> Box<Self> {
        Box::new(self)
    }

    /// Returns a numeric literal if this expression is one.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_cas::SymbolicExpr;
    ///
    /// assert_eq!(SymbolicExpr::number(4.0).as_number(), Some(4.0));
    /// ```
    #[must_use]
    pub fn as_number(&self) -> Option<f64> {
        match self {
            Self::Number(value) => Some(*value),
            _ => None,
        }
    }

    /// Returns true when this expression contains `symbol`.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_cas::SymbolicExpr;
    ///
    /// assert!(SymbolicExpr::symbol("x").contains_symbol("x"));
    /// ```
    #[must_use]
    pub fn contains_symbol(&self, symbol: &str) -> bool {
        match self {
            Self::Number(_) => false,
            Self::Symbol(name) => name == symbol,
            Self::Unary { rhs, .. } => rhs.contains_symbol(symbol),
            Self::Binary { lhs, rhs, .. } => {
                lhs.contains_symbol(symbol) || rhs.contains_symbol(symbol)
            }
            Self::Factorial { value } => value.contains_symbol(symbol),
            Self::FunctionCall { args, .. } => args.iter().any(|arg| arg.contains_symbol(symbol)),
        }
    }
}

impl TryFrom<&Expr> for SymbolicExpr {
    type Error = CasError;

    fn try_from(expr: &Expr) -> Result<Self, Self::Error> {
        match expr {
            Expr::Number(value) => Ok(Self::number(value.to_number().to_f64())),
            Expr::Variable(name) => Ok(Self::symbol(name.clone())),
            Expr::Unary { op, rhs } => Ok(unary(*op, Self::try_from(rhs.as_ref())?)),
            Expr::Binary { op, lhs, rhs } => Ok(binary(
                *op,
                Self::try_from(lhs.as_ref())?,
                Self::try_from(rhs.as_ref())?,
            )),
            Expr::Factorial { value } => Ok(Self::Factorial {
                value: Self::try_from(value.as_ref())?.boxed(),
            }),
            Expr::FunctionCall { name, args } => Ok(Self::call(
                name.clone(),
                args.iter()
                    .map(Self::try_from)
                    .collect::<Result<Vec<_>, _>>()?,
            )),
            Expr::Assignment { .. } => Err(CasError::UnsupportedExpression(
                "assignments are not symbolic expressions".to_owned(),
            )),
        }
    }
}

impl fmt::Display for SymbolicExpr {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.fmt_with_precedence(formatter, 0)
    }
}

impl SymbolicExpr {
    fn fmt_with_precedence(&self, formatter: &mut fmt::Formatter<'_>, parent: u8) -> fmt::Result {
        let precedence = display_precedence(self);
        let parenthesize = precedence < parent;
        if parenthesize {
            formatter.write_str("(")?;
        }

        match self {
            Self::Number(value) => formatter.write_str(&format_number(*value))?,
            Self::Symbol(name) => formatter.write_str(name)?,
            Self::Unary { op, rhs } => {
                match op {
                    UnaryOp::Pos => formatter.write_str("+")?,
                    UnaryOp::Neg => formatter.write_str("-")?,
                }
                rhs.fmt_with_precedence(formatter, precedence)?;
            }
            Self::Binary { op, lhs, rhs } => {
                lhs.fmt_with_precedence(formatter, precedence)?;
                formatter.write_str(match op {
                    BinaryOp::Add => " + ",
                    BinaryOp::Sub => " - ",
                    BinaryOp::Mul => "*",
                    BinaryOp::Div => "/",
                    BinaryOp::Rem => " mod ",
                    BinaryOp::Pow => "^",
                })?;
                let rhs_parent = if matches!(op, BinaryOp::Sub | BinaryOp::Div | BinaryOp::Pow) {
                    precedence + 1
                } else {
                    precedence
                };
                rhs.fmt_with_precedence(formatter, rhs_parent)?;
            }
            Self::Factorial { value } => {
                value.fmt_with_precedence(formatter, precedence)?;
                formatter.write_str("!")?;
            }
            Self::FunctionCall { name, args } => {
                formatter.write_str(name)?;
                formatter.write_str("(")?;
                for (index, arg) in args.iter().enumerate() {
                    if index > 0 {
                        formatter.write_str(", ")?;
                    }
                    arg.fmt_with_precedence(formatter, 0)?;
                }
                formatter.write_str(")")?;
            }
        }

        if parenthesize {
            formatter.write_str(")")?;
        }
        Ok(())
    }
}

pub(crate) fn add(lhs: SymbolicExpr, rhs: SymbolicExpr) -> SymbolicExpr {
    binary(BinaryOp::Add, lhs, rhs)
}

pub(crate) fn sub(lhs: SymbolicExpr, rhs: SymbolicExpr) -> SymbolicExpr {
    binary(BinaryOp::Sub, lhs, rhs)
}

pub(crate) fn mul(lhs: SymbolicExpr, rhs: SymbolicExpr) -> SymbolicExpr {
    binary(BinaryOp::Mul, lhs, rhs)
}

pub(crate) fn div(lhs: SymbolicExpr, rhs: SymbolicExpr) -> SymbolicExpr {
    binary(BinaryOp::Div, lhs, rhs)
}

pub(crate) fn pow(lhs: SymbolicExpr, rhs: SymbolicExpr) -> SymbolicExpr {
    binary(BinaryOp::Pow, lhs, rhs)
}

pub(crate) fn neg(rhs: SymbolicExpr) -> SymbolicExpr {
    unary(UnaryOp::Neg, rhs)
}

pub(crate) fn unary(op: UnaryOp, rhs: SymbolicExpr) -> SymbolicExpr {
    SymbolicExpr::Unary {
        op,
        rhs: rhs.boxed(),
    }
}

pub(crate) fn binary(op: BinaryOp, lhs: SymbolicExpr, rhs: SymbolicExpr) -> SymbolicExpr {
    SymbolicExpr::Binary {
        op,
        lhs: lhs.boxed(),
        rhs: rhs.boxed(),
    }
}

pub(crate) fn approx_zero(value: f64) -> bool {
    value.abs() <= 1e-12
}

pub(crate) fn approx_one(value: f64) -> bool {
    (value - 1.0).abs() <= 1e-12
}

pub(crate) fn is_zero(expr: &SymbolicExpr) -> bool {
    expr.as_number().is_some_and(approx_zero)
}

pub(crate) fn is_one(expr: &SymbolicExpr) -> bool {
    expr.as_number().is_some_and(approx_one)
}

pub(crate) fn normalize_zero(value: f64) -> f64 {
    if approx_zero(value) { 0.0 } else { value }
}

pub(crate) fn is_integer(value: f64) -> bool {
    value.is_finite() && (value - value.round()).abs() <= 1e-12
}

pub(crate) fn format_number(value: f64) -> String {
    let value = normalize_zero(value);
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

fn display_precedence(expr: &SymbolicExpr) -> u8 {
    match expr {
        SymbolicExpr::Binary { op, .. } => match op {
            BinaryOp::Add | BinaryOp::Sub => 10,
            BinaryOp::Mul | BinaryOp::Div | BinaryOp::Rem => 20,
            BinaryOp::Pow => 30,
        },
        SymbolicExpr::Unary { .. } => 25,
        SymbolicExpr::Factorial { .. } => 40,
        SymbolicExpr::Number(_) | SymbolicExpr::Symbol(_) | SymbolicExpr::FunctionCall { .. } => 50,
    }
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
