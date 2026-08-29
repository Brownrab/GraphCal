//! One-dimensional numerical root-finding algorithms.
//!
//! The algorithms in this module operate on finite `f64` values and report
//! convergence diagnostics instead of hiding failed iterations. Fallible
//! variants are provided so callers can preserve expression-evaluation errors.

use std::fmt::Display;

use thiserror::Error;

/// Configuration shared by the root-finding algorithms.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RootFindingOptions {
    /// Absolute tolerance for the root estimate.
    pub abs_tolerance: f64,
    /// Relative tolerance for the root estimate.
    pub rel_tolerance: f64,
    /// Absolute tolerance for the function residual.
    pub residual_tolerance: f64,
    /// Smallest derivative magnitude accepted by Newton-Raphson.
    pub derivative_tolerance: f64,
    /// Maximum number of iterations.
    pub max_iterations: usize,
}

impl Default for RootFindingOptions {
    fn default() -> Self {
        Self {
            abs_tolerance: 1e-12,
            rel_tolerance: 1e-10,
            residual_tolerance: 1e-10,
            derivative_tolerance: 1e-14,
            max_iterations: 100,
        }
    }
}

impl RootFindingOptions {
    fn validate(self) -> Result<(), RootFindingError> {
        let tolerances = [
            ("absolute tolerance", self.abs_tolerance),
            ("relative tolerance", self.rel_tolerance),
            ("residual tolerance", self.residual_tolerance),
            ("derivative tolerance", self.derivative_tolerance),
        ];
        for (name, value) in tolerances {
            if !value.is_finite() || value <= 0.0 {
                return Err(RootFindingError::InvalidOptions(format!(
                    "{name} must be finite and greater than zero"
                )));
            }
        }
        if self.max_iterations == 0 {
            return Err(RootFindingError::InvalidOptions(
                "maximum iterations must be greater than zero".to_owned(),
            ));
        }
        Ok(())
    }

    fn step_tolerance(self, x: f64) -> f64 {
        self.abs_tolerance + self.rel_tolerance * x.abs()
    }
}

/// Result returned by a successful root-finding operation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RootResult {
    /// Estimated root location.
    pub root: f64,
    /// Signed function value at `root`.
    pub residual: f64,
    /// Number of iterations used to obtain the estimate.
    pub iterations: usize,
}

/// Failure reported by a root-finding operation.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum RootFindingError {
    /// The algorithm configuration is invalid.
    #[error("invalid root-finding options: {0}")]
    InvalidOptions(String),
    /// An initial guess or interval endpoint is invalid.
    #[error("invalid root-finding input: {0}")]
    InvalidInput(String),
    /// The function or derivative could not be evaluated.
    #[error("{kind} evaluation failed at x={x}: {message}")]
    EvaluationFailed {
        /// Expression being evaluated.
        kind: &'static str,
        /// Evaluation point.
        x: f64,
        /// Underlying evaluation message.
        message: String,
    },
    /// The function returned a non-finite value.
    #[error("{kind} returned non-finite value {value} at x={x}")]
    NonFiniteValue {
        /// Expression being evaluated.
        kind: &'static str,
        /// Evaluation point.
        x: f64,
        /// Non-finite value returned by the callback.
        value: f64,
    },
    /// Newton-Raphson encountered a derivative too close to zero.
    #[error("derivative is too small at x={x} during iteration {iteration}: {derivative}")]
    ZeroDerivative {
        /// Current estimate.
        x: f64,
        /// Derivative value.
        derivative: f64,
        /// Iteration at which the failure occurred.
        iteration: usize,
    },
    /// The endpoints do not bracket a sign-changing root.
    #[error(
        "function values do not bracket a root: f({left})={left_value}, f({right})={right_value}"
    )]
    NotBracketed {
        /// Left endpoint.
        left: f64,
        /// Right endpoint.
        right: f64,
        /// Function value at the left endpoint.
        left_value: f64,
        /// Function value at the right endpoint.
        right_value: f64,
    },
    /// The iteration limit was reached before convergence.
    #[error(
        "root-finding did not converge after {iterations} iterations (x={estimate}, residual={residual})"
    )]
    DidNotConverge {
        /// Last root estimate.
        estimate: f64,
        /// Absolute residual at the last estimate.
        residual: f64,
        /// Number of iterations performed.
        iterations: usize,
    },
}

/// Finds a root with Newton-Raphson using infallible callbacks.
///
/// Use [`try_newton_raphson`] when evaluating the function or derivative can
/// fail and the underlying error should be included in the diagnostics.
///
/// # Examples
///
/// ```
/// use graphcalc_numerics::{RootFindingOptions, newton_raphson};
///
/// let result = newton_raphson(
///     |x| x.cos() - x,
///     |x| -x.sin() - 1.0,
///     1.0,
///     RootFindingOptions::default(),
/// )
/// .unwrap();
/// assert!((result.root - 0.739_085_133_2).abs() < 1e-9);
/// ```
pub fn newton_raphson<F, D>(
    function: F,
    derivative: D,
    initial_guess: f64,
    options: RootFindingOptions,
) -> Result<RootResult, RootFindingError>
where
    F: FnMut(f64) -> f64,
    D: FnMut(f64) -> f64,
{
    let mut function = function;
    let mut derivative = derivative;
    try_newton_raphson(
        |x| Ok::<f64, String>(function(x)),
        |x| Ok::<f64, String>(derivative(x)),
        initial_guess,
        options,
    )
}

/// Finds a root with Newton-Raphson using fallible callbacks.
///
/// Newton-Raphson uses the update `x[n+1] = x[n] - f(x[n]) / f'(x[n])`.
/// Convergence is accepted when the residual or the estimate step is within
/// the configured tolerance.
pub fn try_newton_raphson<F, D, FunctionError, DerivativeError>(
    mut function: F,
    mut derivative: D,
    initial_guess: f64,
    options: RootFindingOptions,
) -> Result<RootResult, RootFindingError>
where
    F: FnMut(f64) -> Result<f64, FunctionError>,
    D: FnMut(f64) -> Result<f64, DerivativeError>,
    FunctionError: Display,
    DerivativeError: Display,
{
    options.validate()?;
    ensure_finite_input(initial_guess, "initial guess")?;

    let mut x = initial_guess;
    let mut value = evaluate(&mut function, x, "function")?;
    if value.abs() <= options.residual_tolerance {
        return Ok(RootResult {
            root: x,
            residual: value,
            iterations: 0,
        });
    }

    for iteration in 1..=options.max_iterations {
        let slope = evaluate(&mut derivative, x, "derivative")?;
        if slope.abs() <= options.derivative_tolerance {
            return Err(RootFindingError::ZeroDerivative {
                x,
                derivative: slope,
                iteration,
            });
        }

        let next_x = x - value / slope;
        if !next_x.is_finite() {
            return Err(RootFindingError::NonFiniteValue {
                kind: "Newton-Raphson iterate",
                x,
                value: next_x,
            });
        }

        let next_value = evaluate(&mut function, next_x, "function")?;
        let step = (next_x - x).abs();
        if next_value.abs() <= options.residual_tolerance || step <= options.step_tolerance(next_x)
        {
            return Ok(RootResult {
                root: next_x,
                residual: next_value,
                iterations: iteration,
            });
        }

        x = next_x;
        value = next_value;
    }

    Err(RootFindingError::DidNotConverge {
        estimate: x,
        residual: value.abs(),
        iterations: options.max_iterations,
    })
}

/// Finds a sign-changing root with bisection using an infallible callback.
///
/// Use [`try_bisection`] when evaluating the function can fail and the
/// underlying error should be included in the diagnostics.
///
/// # Examples
///
/// ```
/// use graphcalc_numerics::{RootFindingOptions, bisection};
///
/// let result = bisection(
///     |x| x.exp() - 2.0,
///     0.0,
///     1.0,
///     RootFindingOptions::default(),
/// )
/// .unwrap();
/// assert!((result.root - 2.0_f64.ln()).abs() < 1e-9);
/// ```
pub fn bisection<F>(
    function: F,
    left: f64,
    right: f64,
    options: RootFindingOptions,
) -> Result<RootResult, RootFindingError>
where
    F: FnMut(f64) -> f64,
{
    let mut function = function;
    try_bisection(|x| Ok::<f64, String>(function(x)), left, right, options)
}

/// Finds a sign-changing root with bisection using a fallible callback.
///
/// The endpoints are reordered when necessary. One endpoint may be the root;
/// otherwise the function values must have opposite signs.
pub fn try_bisection<F, FunctionError>(
    mut function: F,
    mut left: f64,
    mut right: f64,
    options: RootFindingOptions,
) -> Result<RootResult, RootFindingError>
where
    F: FnMut(f64) -> Result<f64, FunctionError>,
    FunctionError: Display,
{
    options.validate()?;
    ensure_finite_input(left, "left endpoint")?;
    ensure_finite_input(right, "right endpoint")?;

    if left > right {
        std::mem::swap(&mut left, &mut right);
    }

    let mut left_value = evaluate(&mut function, left, "function")?;
    if left_value.abs() <= options.residual_tolerance {
        return Ok(RootResult {
            root: left,
            residual: left_value,
            iterations: 0,
        });
    }

    let right_value = evaluate(&mut function, right, "function")?;
    if right_value.abs() <= options.residual_tolerance {
        return Ok(RootResult {
            root: right,
            residual: right_value,
            iterations: 0,
        });
    }

    if left == right {
        return Err(RootFindingError::InvalidInput(
            "bisection endpoints must be distinct".to_owned(),
        ));
    }

    if left_value.signum() == right_value.signum() {
        return Err(RootFindingError::NotBracketed {
            left,
            right,
            left_value,
            right_value,
        });
    }

    let mut estimate = midpoint(left, right);
    let mut estimate_value = evaluate(&mut function, estimate, "function")?;
    for iteration in 1..=options.max_iterations {
        let half_width = (right * 0.5 - left * 0.5).abs();
        if estimate_value.abs() <= options.residual_tolerance
            || half_width <= options.step_tolerance(estimate)
        {
            return Ok(RootResult {
                root: estimate,
                residual: estimate_value,
                iterations: iteration,
            });
        }

        if left_value.signum() == estimate_value.signum() {
            left = estimate;
            left_value = estimate_value;
        } else {
            right = estimate;
        }

        estimate = midpoint(left, right);
        estimate_value = evaluate(&mut function, estimate, "function")?;
    }

    Err(RootFindingError::DidNotConverge {
        estimate,
        residual: estimate_value.abs(),
        iterations: options.max_iterations,
    })
}

fn evaluate<F, E>(function: &mut F, x: f64, kind: &'static str) -> Result<f64, RootFindingError>
where
    F: FnMut(f64) -> Result<f64, E>,
    E: Display,
{
    let value = function(x).map_err(|error| RootFindingError::EvaluationFailed {
        kind,
        x,
        message: error.to_string(),
    })?;
    if value.is_finite() {
        Ok(value)
    } else {
        Err(RootFindingError::NonFiniteValue { kind, x, value })
    }
}

fn ensure_finite_input(value: f64, name: &str) -> Result<(), RootFindingError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(RootFindingError::InvalidInput(format!(
            "{name} must be finite"
        )))
    }
}

fn midpoint(left: f64, right: f64) -> f64 {
    left * 0.5 + right * 0.5
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newton_raphson_finds_cosine_fixed_point() {
        let result = newton_raphson(
            |x| x.cos() - x,
            |x| -x.sin() - 1.0,
            1.0,
            RootFindingOptions::default(),
        )
        .unwrap();

        assert!((result.root - 0.739_085_133_2).abs() < 1e-9);
        assert!(result.residual.abs() < 1e-10);
        assert!(result.iterations > 0);
    }

    #[test]
    fn bisection_finds_square_root() {
        let result = bisection(|x| x * x - 2.0, 0.0, 2.0, RootFindingOptions::default()).unwrap();

        assert!((result.root - 2.0_f64.sqrt()).abs() < 1e-9);
        assert!(result.residual.abs() < 1e-10);
    }

    #[test]
    fn bisection_accepts_reversed_interval_and_endpoint_root() {
        let result = bisection(|x| x - 2.0, 3.0, 2.0, RootFindingOptions::default()).unwrap();
        assert_eq!(result.root, 2.0);
        assert_eq!(result.iterations, 0);
    }

    #[test]
    fn bisection_rejects_unbracketed_interval() {
        let error =
            bisection(|x| x * x + 1.0, -1.0, 1.0, RootFindingOptions::default()).unwrap_err();

        assert!(matches!(error, RootFindingError::NotBracketed { .. }));
    }

    #[test]
    fn newton_reports_zero_derivative() {
        let error = newton_raphson(|x| x * x + 1.0, |_| 0.0, 1.0, RootFindingOptions::default())
            .unwrap_err();

        assert!(matches!(error, RootFindingError::ZeroDerivative { .. }));
    }

    #[test]
    fn fallible_callback_errors_are_preserved() {
        let error = try_bisection(
            |x| {
                if x < 0.0 {
                    Err("outside domain")
                } else {
                    Ok(x - 1.0)
                }
            },
            -1.0,
            2.0,
            RootFindingOptions::default(),
        )
        .unwrap_err();

        assert!(matches!(
            error,
            RootFindingError::EvaluationFailed {
                kind: "function",
                ..
            }
        ));
    }
}
