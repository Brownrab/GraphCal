//! Numerical evaluator for GraphCalc expression trees.
//!
//! The evaluator currently operates on finite `f64` real values. The public
//! API is shaped so future exact integers, rationals, decimals, complex values,
//! and intervals can be added without coupling the parser or graph layer to UI
//! concerns.

use std::collections::HashMap;
use std::fmt;

use graphcalc_ast::{AssignmentTarget, BinaryOp, Expr, UnaryOp};
use thiserror::Error;

const INTEGER_EPSILON: f64 = 1e-10;
const MAX_FACTORIAL: u64 = 170;
const MAX_RECURSION_DEPTH: usize = 64;

/// Calculator angle mode for trigonometric functions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AngleMode {
    /// Radians.
    Radian,
    /// Degrees.
    Degree,
    /// Gradians.
    Gradian,
}

impl Default for AngleMode {
    fn default() -> Self {
        Self::Radian
    }
}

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
    Value(f64),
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
    /// use graphcalc_evaluator::EvalOutput;
    ///
    /// assert_eq!(EvalOutput::Value(3.0).value(), Some(3.0));
    /// ```
    #[must_use]
    pub fn value(&self) -> Option<f64> {
        match self {
            Self::Value(value) => Some(*value),
            Self::FunctionDefined { .. } => None,
        }
    }
}

impl fmt::Display for EvalOutput {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Value(value) => formatter.write_str(&format_number(*value)),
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
    /// Division or remainder by zero.
    #[error("division by zero")]
    DivisionByZero,
    /// A value is outside the supported real-valued domain.
    #[error("domain error: {0}")]
    DomainError(String),
    /// Factorial input is invalid.
    #[error("factorial requires an integer from 0 to {MAX_FACTORIAL}, found {0}")]
    InvalidFactorial(f64),
    /// A numeric operation overflowed to infinity or NaN.
    #[error("non-finite numeric result in {0}")]
    NonFiniteResult(String),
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
    variables: HashMap<String, f64>,
    functions: HashMap<String, UserFunction>,
    rng_state: u64,
}

impl Default for EvalContext {
    fn default() -> Self {
        let mut variables = HashMap::new();
        variables.insert("Ans".to_owned(), 0.0);
        Self {
            angle_mode: AngleMode::default(),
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

    /// Returns variables currently stored in the context.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_evaluator::EvalContext;
    ///
    /// let context = EvalContext::new();
    /// assert_eq!(context.variables().get("Ans"), Some(&0.0));
    /// ```
    #[must_use]
    pub fn variables(&self) -> &HashMap<String, f64> {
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
    /// use graphcalc_evaluator::EvalContext;
    ///
    /// let mut context = EvalContext::new();
    /// context.set_variable("x", 2.0).unwrap();
    /// assert_eq!(context.variables().get("x"), Some(&2.0));
    /// ```
    pub fn set_variable(&mut self, name: impl Into<String>, value: f64) -> Result<(), EvalError> {
        let name = name.into();
        if is_reserved_constant(&name) {
            return Err(EvalError::ReservedName(name));
        }
        ensure_finite(value, "variable assignment")?;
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
    /// use graphcalc_evaluator::{EvalContext, EvalOutput};
    ///
    /// let mut context = EvalContext::new();
    /// let output = context.evaluate(&Expr::Number(4.0)).unwrap();
    /// assert_eq!(output, EvalOutput::Value(4.0));
    /// ```
    pub fn evaluate(&mut self, expr: &Expr) -> Result<EvalOutput, EvalError> {
        match expr {
            Expr::Assignment { target, value } => self.evaluate_assignment(target, value),
            _ => {
                let value = self.eval_numeric(expr, 0)?;
                self.variables.insert("Ans".to_owned(), value);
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
    ///
    /// let mut context = EvalContext::new();
    /// assert_eq!(context.evaluate_numeric(&Expr::Number(2.5)).unwrap(), 2.5);
    /// ```
    pub fn evaluate_numeric(&mut self, expr: &Expr) -> Result<f64, EvalError> {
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
                self.variables.insert(name.clone(), numeric);
                self.variables.insert("Ans".to_owned(), numeric);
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

    fn eval_numeric(&mut self, expr: &Expr, depth: usize) -> Result<f64, EvalError> {
        if depth > MAX_RECURSION_DEPTH {
            return Err(EvalError::RecursionLimit);
        }

        let value = match expr {
            Expr::Number(value) => *value,
            Expr::Variable(name) => self
                .lookup_variable(name)
                .ok_or_else(|| EvalError::UnknownVariable(name.clone()))?,
            Expr::Unary { op, rhs } => {
                let value = self.eval_numeric(rhs, depth)?;
                match op {
                    UnaryOp::Pos => value,
                    UnaryOp::Neg => -value,
                }
            }
            Expr::Binary { op, lhs, rhs } => {
                let lhs = self.eval_numeric(lhs, depth)?;
                let rhs = self.eval_numeric(rhs, depth)?;
                self.eval_binary(*op, lhs, rhs)?
            }
            Expr::Factorial { value } => {
                let value = self.eval_numeric(value, depth)?;
                factorial(value)?
            }
            Expr::FunctionCall { name, args } => self.eval_function(name, args, depth)?,
            Expr::Assignment { .. } => return Err(EvalError::AssignmentNotNumeric),
        };

        ensure_finite(value, "evaluation")
    }

    fn lookup_variable(&self, name: &str) -> Option<f64> {
        constant_value(name)
            .or_else(|| self.variables.get(name).copied())
            .or_else(|| {
                if name.eq_ignore_ascii_case("ans") {
                    self.variables.get("Ans").copied()
                } else {
                    None
                }
            })
    }

    fn eval_binary(&self, op: BinaryOp, lhs: f64, rhs: f64) -> Result<f64, EvalError> {
        let value = match op {
            BinaryOp::Add => lhs + rhs,
            BinaryOp::Sub => lhs - rhs,
            BinaryOp::Mul => lhs * rhs,
            BinaryOp::Div => {
                if rhs == 0.0 {
                    return Err(EvalError::DivisionByZero);
                }
                lhs / rhs
            }
            BinaryOp::Rem => {
                if rhs == 0.0 {
                    return Err(EvalError::DivisionByZero);
                }
                lhs.rem_euclid(rhs)
            }
            BinaryOp::Pow => {
                let value = lhs.powf(rhs);
                if value.is_nan() {
                    return Err(EvalError::DomainError(format!("{lhs}^{rhs} is not real")));
                }
                value
            }
        };
        ensure_finite(value, "binary operation")
    }

    fn eval_function(&mut self, name: &str, args: &[Expr], depth: usize) -> Result<f64, EvalError> {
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
    ) -> Result<Option<f64>, EvalError> {
        let value = match name {
            "sin" => self.unary(args, depth, name, |context, x| {
                Ok(context.to_radians(x).sin())
            })?,
            "cos" => self.unary(args, depth, name, |context, x| {
                Ok(context.to_radians(x).cos())
            })?,
            "tan" => self.unary(args, depth, name, |context, x| {
                Ok(context.to_radians(x).tan())
            })?,
            "asin" => self.unary(args, depth, name, |context, x| {
                ensure_range(name, x, -1.0, 1.0)?;
                Ok(context.from_radians(x.asin()))
            })?,
            "acos" => self.unary(args, depth, name, |context, x| {
                ensure_range(name, x, -1.0, 1.0)?;
                Ok(context.from_radians(x.acos()))
            })?,
            "atan" => self.unary(args, depth, name, |context, x| {
                Ok(context.from_radians(x.atan()))
            })?,
            "sinh" => self.unary(args, depth, name, |_context, x| Ok(x.sinh()))?,
            "cosh" => self.unary(args, depth, name, |_context, x| Ok(x.cosh()))?,
            "tanh" => self.unary(args, depth, name, |_context, x| Ok(x.tanh()))?,
            "ln" => self.unary(args, depth, name, |_context, x| {
                ensure_positive(name, x)?;
                Ok(x.ln())
            })?,
            "log" => self.eval_log(args, depth)?,
            "exp" => self.unary(args, depth, name, |_context, x| Ok(x.exp()))?,
            "sqrt" => self.unary(args, depth, name, |_context, x| {
                ensure_non_negative(name, x)?;
                Ok(x.sqrt())
            })?,
            "cbrt" => self.unary(args, depth, name, |_context, x| Ok(x.cbrt()))?,
            "abs" => self.unary(args, depth, name, |_context, x| Ok(x.abs()))?,
            "floor" => self.unary(args, depth, name, |_context, x| Ok(x.floor()))?,
            "ceil" => self.unary(args, depth, name, |_context, x| Ok(x.ceil()))?,
            "round" => self.unary(args, depth, name, |_context, x| Ok(x.round()))?,
            "factorial" => self.unary(args, depth, name, |_context, x| factorial(x))?,
            "gcd" => self.binary_integer(args, depth, name, gcd_i64)? as f64,
            "lcm" => self.binary_integer(args, depth, name, lcm_i64)? as f64,
            "min" => self.fold_variadic(args, depth, name, f64::min)?,
            "max" => self.fold_variadic(args, depth, name, f64::max)?,
            "pow" => self.binary(args, depth, name, |_context, lhs, rhs| {
                let value = lhs.powf(rhs);
                if value.is_nan() {
                    Err(EvalError::DomainError(format!("{lhs}^{rhs} is not real")))
                } else {
                    Ok(value)
                }
            })?,
            "random" => {
                expect_arity(name, args, "0", 0)?;
                self.next_random()
            }
            _ => return Ok(None),
        };

        Ok(Some(ensure_finite(value, name)?))
    }

    fn unary(
        &mut self,
        args: &[Expr],
        depth: usize,
        name: &str,
        operation: impl FnOnce(&Self, f64) -> Result<f64, EvalError>,
    ) -> Result<f64, EvalError> {
        expect_arity(name, args, "1", 1)?;
        let value = self.eval_numeric(&args[0], depth)?;
        operation(self, value)
    }

    fn binary(
        &mut self,
        args: &[Expr],
        depth: usize,
        name: &str,
        operation: impl FnOnce(&Self, f64, f64) -> Result<f64, EvalError>,
    ) -> Result<f64, EvalError> {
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
        Ok(operation(to_i64(lhs, name)?, to_i64(rhs, name)?))
    }

    fn fold_variadic(
        &mut self,
        args: &[Expr],
        depth: usize,
        name: &str,
        operation: impl Fn(f64, f64) -> f64,
    ) -> Result<f64, EvalError> {
        if args.is_empty() {
            return Err(EvalError::Arity {
                name: name.to_owned(),
                expected: "at least 1".to_owned(),
                found: 0,
            });
        }

        let mut values = args.iter().map(|arg| self.eval_numeric(arg, depth));
        let first = values.next().expect("args is not empty")?;
        values.try_fold(first, |acc, value| Ok(operation(acc, value?)))
    }

    fn eval_log(&mut self, args: &[Expr], depth: usize) -> Result<f64, EvalError> {
        match args.len() {
            1 => {
                let value = self.eval_numeric(&args[0], depth)?;
                ensure_positive("log", value)?;
                Ok(value.log10())
            }
            2 => {
                let value = self.eval_numeric(&args[0], depth)?;
                let base = self.eval_numeric(&args[1], depth)?;
                ensure_positive("log", value)?;
                ensure_positive("log base", base)?;
                if (base - 1.0).abs() < f64::EPSILON {
                    return Err(EvalError::DomainError("log base cannot be 1".to_owned()));
                }
                Ok(value.log(base))
            }
            found => Err(EvalError::Arity {
                name: "log".to_owned(),
                expected: "1 or 2".to_owned(),
                found,
            }),
        }
    }

    fn to_radians(&self, value: f64) -> f64 {
        match self.angle_mode {
            AngleMode::Radian => value,
            AngleMode::Degree => value.to_radians(),
            AngleMode::Gradian => value * std::f64::consts::PI / 200.0,
        }
    }

    fn from_radians(&self, value: f64) -> f64 {
        match self.angle_mode {
            AngleMode::Radian => value,
            AngleMode::Degree => value.to_degrees(),
            AngleMode::Gradian => value * 200.0 / std::f64::consts::PI,
        }
    }

    fn next_random(&mut self) -> f64 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng_state = x;
        x as f64 / u64::MAX as f64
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
    let value = if value == -0.0 { 0.0 } else { value };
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

fn constant_value(name: &str) -> Option<f64> {
    match name {
        "pi" | "π" => Some(std::f64::consts::PI),
        "e" => Some(std::f64::consts::E),
        "tau" | "τ" => Some(std::f64::consts::TAU),
        "phi" | "φ" => Some(1.618_033_988_749_895),
        _ => None,
    }
}

fn is_reserved_constant(name: &str) -> bool {
    constant_value(name).is_some()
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

fn ensure_finite(value: f64, context: &str) -> Result<f64, EvalError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(EvalError::NonFiniteResult(context.to_owned()))
    }
}

fn ensure_non_negative(name: &str, value: f64) -> Result<(), EvalError> {
    if value >= 0.0 {
        Ok(())
    } else {
        Err(EvalError::DomainError(format!("{name} requires x >= 0")))
    }
}

fn ensure_positive(name: &str, value: f64) -> Result<(), EvalError> {
    if value > 0.0 {
        Ok(())
    } else {
        Err(EvalError::DomainError(format!("{name} requires x > 0")))
    }
}

fn ensure_range(name: &str, value: f64, min: f64, max: f64) -> Result<(), EvalError> {
    if (min..=max).contains(&value) {
        Ok(())
    } else {
        Err(EvalError::DomainError(format!(
            "{name} requires {min} <= x <= {max}"
        )))
    }
}

fn factorial(value: f64) -> Result<f64, EvalError> {
    if !is_integer(value) || value < 0.0 || value > MAX_FACTORIAL as f64 {
        return Err(EvalError::InvalidFactorial(value));
    }

    let n = value.round() as u64;
    Ok((1..=n).fold(1.0, |acc, value| acc * value as f64))
}

fn is_integer(value: f64) -> bool {
    value.is_finite() && (value - value.round()).abs() <= INTEGER_EPSILON
}

fn to_i64(value: f64, name: &str) -> Result<i64, EvalError> {
    if !is_integer(value) || value < i64::MIN as f64 + 1.0 || value > i64::MAX as f64 {
        return Err(EvalError::DomainError(format!(
            "{name} requires integer arguments"
        )));
    }
    Ok(value.round() as i64)
}

fn gcd_i64(lhs: i64, rhs: i64) -> i64 {
    let mut a = lhs.abs();
    let mut b = rhs.abs();
    while b != 0 {
        let next = a % b;
        a = b;
        b = next;
    }
    a
}

fn lcm_i64(lhs: i64, rhs: i64) -> i64 {
    if lhs == 0 || rhs == 0 {
        0
    } else {
        (lhs / gcd_i64(lhs, rhs) * rhs).abs()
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
    fn stores_variable_and_user_function() {
        let mut context = EvalContext::new();
        let assign = parse_expression("a=5").unwrap();
        context.evaluate(&assign).unwrap();

        let define = parse_expression("f(x)=x^2+a").unwrap();
        context.evaluate(&define).unwrap();

        let call = parse_expression("f(3)").unwrap();
        assert_eq!(context.evaluate(&call).unwrap().value(), Some(14.0));
    }
}
