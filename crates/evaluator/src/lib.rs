//! Numerical evaluator for GraphCalc expression trees.
//!
//! Arithmetic stays exact for integers and rationals. Transcendental functions
//! and mixed exact/real operations convert through [`Number::to_approximate_f64`].

use std::collections::HashMap;
use std::fmt;

use graphcalc_ast::{AssignmentTarget, BinaryOp, Expr, UnaryOp};
pub use graphcalc_core::{AngleMode, DisplayMode};
pub use graphcalc_numerics::Number;
use graphcalc_numerics::{
    NumericError, constant_value, ensure_non_negative, ensure_positive,
    format_number as format_numeric_number, gcd_i64, inverse_trig, is_reserved_constant, lcm_i64,
    trig, unary_real,
};
use thiserror::Error;

const MAX_RECURSION_DEPTH: usize = 64;

/// A user-defined function stored in an evaluation context.
#[derive(Debug, Clone, PartialEq)]
pub struct UserFunction {
    /// Formal parameter names.
    pub parameters: Vec<String>,
    /// Function body expression.
    pub body: Expr,
}

/// Result of evaluating a top-level expression.
#[derive(Debug, Clone, PartialEq)]
pub enum EvalOutput {
    /// A numeric result.
    Value(Number),
    /// A user-defined function was installed in the context.
    FunctionDefined {
        /// Function name.
        name: String,
        /// Number of parameters.
        arity: usize,
    },
}

impl EvalOutput {
    /// Returns the numeric value when this output is numeric.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_evaluator::{EvalOutput, Number};
    ///
    /// assert_eq!(EvalOutput::Value(Number::Integer(3)).value(), Some(3.0));
    /// ```
    #[must_use]
    pub fn value(&self) -> Option<f64> {
        self.number_value()
            .and_then(|value| value.to_approximate_f64().ok())
    }

    /// Returns the numeric value without converting it to `f64`.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_evaluator::{EvalOutput, Number};
    ///
    /// assert_eq!(EvalOutput::Value(Number::Integer(3)).number_value(), Some(Number::Integer(3)));
    /// ```
    #[must_use]
    pub fn number_value(&self) -> Option<Number> {
        match self {
            Self::Value(value) => Some(value.clone()),
            Self::FunctionDefined { .. } => None,
        }
    }
}

impl fmt::Display for EvalOutput {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Value(value) => {
                formatter.write_str(&format_numeric_number(value, DisplayMode::Decimal))
            }
            Self::FunctionDefined { name, arity } => write!(formatter, "defined {name}/{arity}"),
        }
    }
}

/// Error returned when an expression cannot be evaluated numerically.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum EvalError {
    /// A variable was referenced before assignment.
    #[error("unknown variable `{0}`")]
    UnknownVariable(String),
    /// A function name is neither a builtin nor a user-defined function.
    #[error("unknown function `{0}`")]
    UnknownFunction(String),
    /// A function received an invalid number of arguments.
    #[error("function `{name}` expected {expected} argument(s), found {found}")]
    Arity {
        /// Function name.
        name: String,
        /// Expected arity description.
        expected: String,
        /// Received argument count.
        found: usize,
    },
    /// Numeric operation error.
    #[error(transparent)]
    Numeric(#[from] NumericError),
    /// Assignment cannot be used where a numeric value is required.
    #[error("assignment does not produce a reusable numeric expression")]
    AssignmentNotNumeric,
    /// Constants cannot be overwritten by variables.
    #[error("`{0}` is a reserved constant name")]
    ReservedName(String),
    /// User-defined function recursion exceeded the safety limit.
    #[error("maximum function recursion depth exceeded")]
    RecursionLimit,
}

/// Mutable state for expression evaluation.
#[derive(Debug, Clone)]
pub struct EvalContext {
    angle_mode: AngleMode,
    display_mode: DisplayMode,
    variables: HashMap<String, Number>,
    functions: HashMap<String, UserFunction>,
    rng_state: u64,
}

impl Default for EvalContext {
    fn default() -> Self {
        let mut variables = HashMap::new();
        variables.insert("Ans".to_owned(), Number::Integer(0));
        Self {
            angle_mode: AngleMode::default(),
            display_mode: DisplayMode::default(),
            variables,
            functions: HashMap::new(),
            rng_state: 0x9e37_79b9_7f4a_7c15,
        }
    }
}

impl EvalContext {
    /// Creates a default evaluation context.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_evaluator::EvalContext;
    ///
    /// let context = EvalContext::new();
    /// assert!(context.variables().contains_key("Ans"));
    /// ```
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the current angle mode.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_evaluator::{AngleMode, EvalContext};
    ///
    /// assert_eq!(EvalContext::new().angle_mode(), AngleMode::Radian);
    /// ```
    #[must_use]
    pub fn angle_mode(&self) -> AngleMode {
        self.angle_mode
    }

    /// Sets the angle mode used by trigonometric functions.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_evaluator::{AngleMode, EvalContext};
    ///
    /// let mut context = EvalContext::new();
    /// context.set_angle_mode(AngleMode::Degree);
    /// assert_eq!(context.angle_mode(), AngleMode::Degree);
    /// ```
    pub fn set_angle_mode(&mut self, mode: AngleMode) {
        self.angle_mode = mode;
    }

    /// Returns the current display mode.
    #[must_use]
    pub fn display_mode(&self) -> DisplayMode {
        self.display_mode
    }

    /// Sets the display mode used when formatting numeric results.
    pub fn set_display_mode(&mut self, mode: DisplayMode) {
        self.display_mode = mode;
    }

    /// Returns variables currently stored in the context.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_evaluator::{EvalContext, Number};
    ///
    /// let context = EvalContext::new();
    /// assert_eq!(context.variables().get("Ans"), Some(&Number::Integer(0)));
    /// ```
    #[must_use]
    pub fn variables(&self) -> &HashMap<String, Number> {
        &self.variables
    }

    /// Returns user-defined functions currently stored in the context.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_evaluator::EvalContext;
    ///
    /// assert!(EvalContext::new().functions().is_empty());
    /// ```
    #[must_use]
    pub fn functions(&self) -> &HashMap<String, UserFunction> {
        &self.functions
    }

    /// Assigns a variable in the context.
    ///
    /// # Errors
    ///
    /// Returns an error when `name` is a reserved mathematical constant.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_evaluator::{EvalContext, Number};
    ///
    /// let mut context = EvalContext::new();
    /// context.set_variable("x", 2.0).unwrap();
    /// assert!(context.variables().get("x").unwrap().is_approximate());
    /// ```
    pub fn set_variable(&mut self, name: impl Into<String>, value: f64) -> Result<(), EvalError> {
        self.set_numeric_variable(name, Number::from_approximate_f64(value)?)
    }

    /// Assigns a numeric value in the context without forcing it through `f64`.
    ///
    /// # Errors
    ///
    /// Returns an error when `name` is a reserved mathematical constant.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_evaluator::{EvalContext, Number};
    ///
    /// let mut context = EvalContext::new();
    /// context.set_numeric_variable("n", Number::Integer(2)).unwrap();
    /// assert_eq!(context.variables().get("n"), Some(&Number::Integer(2)));
    /// ```
    pub fn set_numeric_variable(
        &mut self,
        name: impl Into<String>,
        value: Number,
    ) -> Result<(), EvalError> {
        let name = name.into();
        if is_reserved_constant(&name) {
            return Err(EvalError::ReservedName(name));
        }
        self.variables.insert(name, value);
        Ok(())
    }

    /// Evaluates a top-level expression and updates context state.
    ///
    /// # Errors
    ///
    /// Returns an error when evaluation fails, for example because a variable
    /// is unknown or a function argument is outside its real-valued domain.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_ast::Expr;
    /// use graphcalc_evaluator::{EvalContext, EvalOutput, Number};
    /// use graphcalc_numerics::NumericLiteral;
    ///
    /// let mut context = EvalContext::new();
    /// let output = context.evaluate(&Expr::Number(NumericLiteral::parse("4").unwrap())).unwrap();
    /// assert_eq!(output, EvalOutput::Value(Number::Integer(4)));
    /// ```
    pub fn evaluate(&mut self, expr: &Expr) -> Result<EvalOutput, EvalError> {
        match expr {
            Expr::Assignment { target, value } => self.evaluate_assignment(target, value),
            _ => {
                let value = self.eval_numeric(expr, 0)?;
                self.variables.insert("Ans".to_owned(), value.clone());
                Ok(EvalOutput::Value(value))
            }
        }
    }

    /// Evaluates an expression as a numeric value without updating `Ans`.
    ///
    /// # Errors
    ///
    /// Returns an error when the expression is an assignment or cannot be
    /// evaluated as a finite real number.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_ast::Expr;
    /// use graphcalc_evaluator::EvalContext;
    /// use graphcalc_numerics::NumericLiteral;
    ///
    /// let mut context = EvalContext::new();
    /// assert_eq!(context.evaluate_numeric(&Expr::Number(NumericLiteral::parse("2.5").unwrap())).unwrap(), 2.5);
    /// ```
    pub fn evaluate_numeric(&mut self, expr: &Expr) -> Result<f64, EvalError> {
        Ok(self.evaluate_number(expr)?.to_f64())
    }

    /// Evaluates an expression as a numeric value without updating `Ans`.
    ///
    /// # Errors
    ///
    /// Returns an error when the expression is an assignment or cannot be
    /// evaluated as a finite real number.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_ast::Expr;
    /// use graphcalc_evaluator::{EvalContext, Number};
    /// use graphcalc_numerics::NumericLiteral;
    ///
    /// let mut context = EvalContext::new();
    /// assert_eq!(context.evaluate_number(&Expr::Number(NumericLiteral::parse("2").unwrap())).unwrap(), Number::Integer(2));
    /// ```
    pub fn evaluate_number(&mut self, expr: &Expr) -> Result<Number, EvalError> {
        self.eval_numeric(expr, 0)
    }

    fn evaluate_assignment(
        &mut self,
        target: &AssignmentTarget,
        value: &Expr,
    ) -> Result<EvalOutput, EvalError> {
        match target {
            AssignmentTarget::Variable(name) => {
                if is_reserved_constant(name) {
                    return Err(EvalError::ReservedName(name.clone()));
                }
                let numeric = self.eval_numeric(value, 0)?;
                self.variables.insert(name.clone(), numeric.clone());
                self.variables.insert("Ans".to_owned(), numeric.clone());
                Ok(EvalOutput::Value(numeric))
            }
            AssignmentTarget::Function { name, parameters } => {
                self.functions.insert(
                    name.clone(),
                    UserFunction {
                        parameters: parameters.clone(),
                        body: value.clone(),
                    },
                );
                Ok(EvalOutput::FunctionDefined {
                    name: name.clone(),
                    arity: parameters.len(),
                })
            }
        }
    }

    fn eval_numeric(&mut self, expr: &Expr, depth: usize) -> Result<Number, EvalError> {
        if depth > MAX_RECURSION_DEPTH {
            return Err(EvalError::RecursionLimit);
        }

        let value = match expr {
            Expr::Number(value) => value.to_number(),
            Expr::Variable(name) => self
                .lookup_variable(name)
                .ok_or_else(|| EvalError::UnknownVariable(name.clone()))?,
            Expr::Unary { op, rhs } => {
                let value = self.eval_numeric(rhs, depth)?;
                match op {
                    UnaryOp::Pos => value,
                    UnaryOp::Neg => value.neg_checked()?,
                }
            }
            Expr::Binary { op, lhs, rhs } => {
                let lhs = self.eval_numeric(lhs, depth)?;
                let rhs = self.eval_numeric(rhs, depth)?;
                self.eval_binary(*op, lhs, rhs)?
            }
            Expr::Factorial { value } => {
                let value = self.eval_numeric(value, depth)?;
                value.factorial_checked()?
            }
            Expr::FunctionCall { name, args } => self.eval_function(name, args, depth)?,
            Expr::Assignment { .. } => return Err(EvalError::AssignmentNotNumeric),
        };

        Ok(value)
    }

    fn lookup_variable(&self, name: &str) -> Option<Number> {
        constant_value(name)
            .or_else(|| self.variables.get(name).cloned())
            .or_else(|| {
                if name.eq_ignore_ascii_case("ans") {
                    self.variables.get("Ans").cloned()
                } else {
                    None
                }
            })
    }

    fn eval_binary(&self, op: BinaryOp, lhs: Number, rhs: Number) -> Result<Number, EvalError> {
        Ok(match op {
            BinaryOp::Add => lhs.add_checked(&rhs)?,
            BinaryOp::Sub => lhs.sub_checked(&rhs)?,
            BinaryOp::Mul => lhs.mul_checked(&rhs)?,
            BinaryOp::Div => lhs.div_checked(&rhs)?,
            BinaryOp::Rem => lhs.rem_checked(&rhs)?,
            BinaryOp::Pow => lhs.pow_checked(&rhs)?,
        })
    }

    fn eval_function(
        &mut self,
        name: &str,
        args: &[Expr],
        depth: usize,
    ) -> Result<Number, EvalError> {
        let lowered = name.to_lowercase();
        if let Some(value) = self.eval_builtin(&lowered, args, depth)? {
            return Ok(value);
        }

        let function = self
            .functions
            .get(name)
            .cloned()
            .ok_or_else(|| EvalError::UnknownFunction(name.to_owned()))?;
        if function.parameters.len() != args.len() {
            return Err(EvalError::Arity {
                name: name.to_owned(),
                expected: function.parameters.len().to_string(),
                found: args.len(),
            });
        }

        let values = args
            .iter()
            .map(|arg| self.eval_numeric(arg, depth))
            .collect::<Result<Vec<_>, _>>()?;

        let saved_variables = self.variables.clone();
        for (parameter, value) in function.parameters.iter().zip(values) {
            self.variables.insert(parameter.clone(), value);
        }
        let result = self.eval_numeric(&function.body, depth + 1);
        self.variables = saved_variables;
        result
    }

    fn eval_builtin(
        &mut self,
        name: &str,
        args: &[Expr],
        depth: usize,
    ) -> Result<Option<Number>, EvalError> {
        let value = match name {
            "sin" => self.unary(args, depth, name, |context, x| {
                Ok(trig(&x, context.angle_mode, "sin", f64::sin)?)
            })?,
            "cos" => self.unary(args, depth, name, |context, x| {
                Ok(trig(&x, context.angle_mode, "cos", f64::cos)?)
            })?,
            "tan" => self.unary(args, depth, name, |context, x| {
                Ok(trig(&x, context.angle_mode, "tan", f64::tan)?)
            })?,
            "asin" => self.unary(args, depth, name, |context, x| {
                Ok(inverse_trig(&x, context.angle_mode, "asin", f64::asin)?)
            })?,
            "acos" => self.unary(args, depth, name, |context, x| {
                Ok(inverse_trig(&x, context.angle_mode, "acos", f64::acos)?)
            })?,
            "atan" => self.unary(args, depth, name, |context, x| {
                Number::from_approximate_f64(
                    context
                        .angle_mode
                        .from_radians(x.to_approximate_f64()?.atan()),
                )
                .map_err(Into::into)
            })?,
            "sinh" => self.unary(args, depth, name, |_context, x| {
                unary_real(&x, "sinh", f64::sinh).map_err(Into::into)
            })?,
            "cosh" => self.unary(args, depth, name, |_context, x| {
                unary_real(&x, "cosh", f64::cosh).map_err(Into::into)
            })?,
            "tanh" => self.unary(args, depth, name, |_context, x| {
                unary_real(&x, "tanh", f64::tanh).map_err(Into::into)
            })?,
            "ln" => self.unary(args, depth, name, |_context, x| {
                ensure_positive(name, &x)?;
                unary_real(&x, "ln", f64::ln).map_err(Into::into)
            })?,
            "log" => self.eval_log(args, depth)?,
            "exp" => self.unary(args, depth, name, |_context, x| {
                unary_real(&x, "exp", f64::exp).map_err(Into::into)
            })?,
            "sqrt" => self.unary(args, depth, name, |_context, x| {
                ensure_non_negative(name, &x)?;
                unary_real(&x, "sqrt", f64::sqrt).map_err(Into::into)
            })?,
            "cbrt" => self.unary(args, depth, name, |_context, x| {
                unary_real(&x, "cbrt", f64::cbrt).map_err(Into::into)
            })?,
            "abs" => self.unary(args, depth, name, |_context, x| {
                x.abs_checked().map_err(Into::into)
            })?,
            "floor" => self.unary(args, depth, name, |_context, x| {
                x.floor_checked().map_err(Into::into)
            })?,
            "ceil" => self.unary(args, depth, name, |_context, x| {
                x.ceil_checked().map_err(Into::into)
            })?,
            "round" => self.unary(args, depth, name, |_context, x| {
                x.round_checked().map_err(Into::into)
            })?,
            "factorial" => self.unary(args, depth, name, |_context, x| {
                x.factorial_checked().map_err(Into::into)
            })?,
            "gcd" => Number::Integer(self.binary_integer(args, depth, name, gcd_i64)?),
            "lcm" => Number::Integer(self.binary_integer(args, depth, name, lcm_i64)?),
            "min" => self.fold_variadic(args, depth, name, f64::min)?,
            "max" => self.fold_variadic(args, depth, name, f64::max)?,
            "pow" => self.binary(args, depth, name, |_context, lhs, rhs| {
                lhs.pow_checked(&rhs).map_err(Into::into)
            })?,
            "random" => {
                expect_arity(name, args, "0", 0)?;
                self.next_random()
            }
            _ => return Ok(None),
        };

        Ok(Some(value))
    }

    fn unary(
        &mut self,
        args: &[Expr],
        depth: usize,
        name: &str,
        operation: impl FnOnce(&Self, Number) -> Result<Number, EvalError>,
    ) -> Result<Number, EvalError> {
        expect_arity(name, args, "1", 1)?;
        let value = self.eval_numeric(&args[0], depth)?;
        operation(self, value)
    }

    fn binary(
        &mut self,
        args: &[Expr],
        depth: usize,
        name: &str,
        operation: impl FnOnce(&Self, Number, Number) -> Result<Number, EvalError>,
    ) -> Result<Number, EvalError> {
        expect_arity(name, args, "2", 2)?;
        let lhs = self.eval_numeric(&args[0], depth)?;
        let rhs = self.eval_numeric(&args[1], depth)?;
        operation(self, lhs, rhs)
    }

    fn binary_integer(
        &mut self,
        args: &[Expr],
        depth: usize,
        name: &str,
        operation: impl FnOnce(i64, i64) -> i64,
    ) -> Result<i64, EvalError> {
        expect_arity(name, args, "2", 2)?;
        let lhs = self.eval_numeric(&args[0], depth)?;
        let rhs = self.eval_numeric(&args[1], depth)?;
        Ok(operation(lhs.to_i64(name)?, rhs.to_i64(name)?))
    }

    fn fold_variadic(
        &mut self,
        args: &[Expr],
        depth: usize,
        name: &str,
        operation: impl Fn(f64, f64) -> f64,
    ) -> Result<Number, EvalError> {
        if args.is_empty() {
            return Err(EvalError::Arity {
                name: name.to_owned(),
                expected: "at least 1".to_owned(),
                found: 0,
            });
        }

        let mut values = args.iter().map(|arg| self.eval_numeric(arg, depth));
        let first = values.next().expect("args is not empty")?;
        let result = values.try_fold(first.to_approximate_f64()?, |acc, value| {
            Ok::<_, EvalError>(operation(acc, value?.to_approximate_f64()?))
        })?;
        Ok(Number::from_approximate_f64(result)?)
    }

    fn eval_log(&mut self, args: &[Expr], depth: usize) -> Result<Number, EvalError> {
        match args.len() {
            1 => {
                let value = self.eval_numeric(&args[0], depth)?;
                ensure_positive("log", &value)?;
                Ok(unary_real(&value, "log", f64::log10)?)
            }
            2 => {
                let value = self.eval_numeric(&args[0], depth)?;
                let base = self.eval_numeric(&args[1], depth)?;
                ensure_positive("log", &value)?;
                ensure_positive("log base", &base)?;
                if (base.to_approximate_f64()? - 1.0).abs() < f64::EPSILON {
                    return Err(NumericError::DomainError("log base cannot be 1".to_owned()).into());
                }
                Ok(Number::from_approximate_f64(
                    value.to_approximate_f64()?.log(base.to_approximate_f64()?),
                )?)
            }
            found => Err(EvalError::Arity {
                name: "log".to_owned(),
                expected: "1 or 2".to_owned(),
                found,
            }),
        }
    }

    fn next_random(&mut self) -> Number {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng_state = x;
        Number::Real(x as f64 / u64::MAX as f64)
    }
}

/// Formats an evaluation result using the selected display mode.
#[must_use]
pub fn format_eval_output(output: &EvalOutput, mode: DisplayMode) -> String {
    match output {
        EvalOutput::Value(value) => format_numeric_with_mode(value, mode),
        EvalOutput::FunctionDefined { name, arity } => format!("defined {name}/{arity}"),
    }
}

/// Formats a finite calculator result for display.
///
/// # Examples
///
/// ```
/// use graphcalc_evaluator::format_number;
///
/// assert_eq!(format_number(2.0), "2");
/// ```
#[must_use]
pub fn format_number(value: f64) -> String {
    match Number::from_approximate_f64(value) {
        Ok(value) => format_numeric_number(&value, DisplayMode::Decimal),
        Err(_) => value.to_string(),
    }
}

/// Formats a calculator number for display without converting through callers.
///
/// # Examples
///
/// ```
/// use graphcalc_evaluator::{format_numeric, Number};
///
/// assert_eq!(format_numeric(&Number::Integer(2)), "2");
/// ```
#[must_use]
pub fn format_numeric(value: &Number) -> String {
    format_numeric_number(value, DisplayMode::Decimal)
}

/// Formats a calculator number using the selected display mode.
#[must_use]
pub fn format_numeric_with_mode(value: &Number, mode: DisplayMode) -> String {
    format_numeric_number(value, mode)
}

fn expect_arity(
    name: &str,
    args: &[Expr],
    expected: &str,
    expected_count: usize,
) -> Result<(), EvalError> {
    if args.len() == expected_count {
        Ok(())
    } else {
        Err(EvalError::Arity {
            name: name.to_owned(),
            expected: expected.to_owned(),
            found: args.len(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use graphcalc_parser::parse_expression;

    fn eval(input: &str) -> f64 {
        let expr = parse_expression(input).unwrap();
        let mut context = EvalContext::new();
        context.evaluate(&expr).unwrap().value().unwrap()
    }

    #[test]
    fn evaluates_implicit_multiplication() {
        assert!((eval("2pi") - std::f64::consts::TAU).abs() < 1e-12);
        assert_eq!(eval("2(3+4)"), 14.0);
    }

    #[test]
    fn evaluates_unary_power_precedence() {
        assert_eq!(eval("-2^2"), -4.0);
    }

    #[test]
    fn supports_degree_mode() {
        let expr = parse_expression("sin(30)").unwrap();
        let mut context = EvalContext::new();
        context.set_angle_mode(AngleMode::Degree);

        let value = context.evaluate(&expr).unwrap().value().unwrap();
        assert!((value - 0.5).abs() < 1e-12);
    }

    #[test]
    fn evaluates_exact_rational_division() {
        let expr = parse_expression("1/3 + 1/6").unwrap();
        let mut context = EvalContext::new();
        context.set_display_mode(DisplayMode::Fraction);
        let output = context.evaluate(&expr).unwrap();
        assert_eq!(format_eval_output(&output, context.display_mode()), "1/2");
    }

    #[test]
    fn stores_variable_and_user_function() {
        let mut context = EvalContext::new();
        let assign = parse_expression("a=5").unwrap();
        context.evaluate(&assign).unwrap();

        let define = parse_expression("f(x)=x^2+a").unwrap();
        context.evaluate(&define).unwrap();

        let call = parse_expression("f(3)").unwrap();
        assert_eq!(context.evaluate(&call).unwrap().value(), Some(14.0));
    }

    #[test]
    fn abs_of_integer_stays_exact() {
        let expr = parse_expression("abs(-12)").unwrap();
        let mut context = EvalContext::new();
        assert_eq!(
            context.evaluate(&expr).unwrap().number_value(),
            Some(Number::Integer(12))
        );
    }
}
