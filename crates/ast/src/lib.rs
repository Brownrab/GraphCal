//! Shared expression tree definitions for GraphCalc.
//!
//! This crate intentionally contains no parsing, evaluation, graphing, or UI
//! logic. Keeping the AST isolated prevents higher layers from leaking into the
//! mathematical core.

use graphcalc_numerics::NumericLiteral;
use serde::{Deserialize, Serialize};

/// A parsed mathematical expression.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Expr {
    /// A numeric literal preserving source precision.
    Number(NumericLiteral),
    /// A named variable or constant.
    Variable(String),
    /// A prefix unary expression.
    Unary {
        /// Unary operator.
        op: UnaryOp,
        /// Operand.
        rhs: Box<Expr>,
    },
    /// A binary expression.
    Binary {
        /// Binary operator.
        op: BinaryOp,
        /// Left operand.
        lhs: Box<Expr>,
        /// Right operand.
        rhs: Box<Expr>,
    },
    /// A postfix factorial expression.
    Factorial {
        /// Operand.
        value: Box<Expr>,
    },
    /// A function call such as `sin(x)` or `gcd(24, 18)`.
    FunctionCall {
        /// Function name.
        name: String,
        /// Function arguments.
        args: Vec<Expr>,
    },
    /// A variable or user-function assignment.
    Assignment {
        /// Assignment target.
        target: AssignmentTarget,
        /// Assigned expression or function body.
        value: Box<Expr>,
    },
}

impl Expr {
    /// Creates a boxed expression.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_ast::Expr;
    /// use graphcalc_numerics::NumericLiteral;
    ///
    /// let expr = Expr::Number(NumericLiteral::parse("2").unwrap()).boxed();
    /// assert!(matches!(*expr, Expr::Number(NumericLiteral::Integer(2))));
    /// ```
    #[must_use]
    pub fn boxed(self) -> Box<Self> {
        Box::new(self)
    }
}

/// A target on the left-hand side of an assignment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AssignmentTarget {
    /// Variable assignment, for example `a = 42`.
    Variable(String),
    /// Function assignment, for example `f(x) = x^2 + 1`.
    Function {
        /// Function name.
        name: String,
        /// Formal parameter names.
        parameters: Vec<String>,
    },
}

/// Prefix unary operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnaryOp {
    /// Unary plus.
    Pos,
    /// Unary negation.
    Neg,
}

/// Binary operators ordered by mathematical precedence in the parser.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BinaryOp {
    /// Addition.
    Add,
    /// Subtraction.
    Sub,
    /// Multiplication, including implicit multiplication.
    Mul,
    /// Division.
    Div,
    /// Remainder/modulo.
    Rem,
    /// Exponentiation.
    Pow,
}
