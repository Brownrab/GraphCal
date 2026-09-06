//! One-dimensional numerical optimization and extrema finding algorithms.

use std::fmt::Display;
use thiserror::Error;

/// Optimization objective (minimization or maximization).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OptimizationGoal {
    /// Search for a local minimum.
    #[default]
    Minimize,
    /// Search for a local maximum.
    Maximize,
}

/// Configuration options for numerical optimization.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OptimizationOptions {
    /// Absolute tolerance for the coordinate estimate.
    pub abs_tolerance: f64,
    /// Relative tolerance for the coordinate estimate.
    pub rel_tolerance: f64,
    /// Maximum number of iterations allowed.
    pub max_iterations: usize,
    /// Optimization objective (minimization or maximization).
    pub goal: OptimizationGoal,
}

impl Default for OptimizationOptions {
    fn default() -> Self {
        Self {
            abs_tolerance: 1e-8,
            rel_tolerance: 1e-6,
            max_iterations: 100,
            goal: OptimizationGoal::Minimize,
        }
    }
}

impl OptimizationOptions {
    /// Validates the configuration parameters.
    pub fn validate(self) -> Result<(), OptimizationError> {
        if !self.abs_tolerance.is_finite() || self.abs_tolerance <= 0.0 {
            return Err(OptimizationError::InvalidOptions(
                "absolute tolerance must be finite and greater than zero".to_owned(),
            ));
        }
        if !self.rel_tolerance.is_finite() || self.rel_tolerance < 0.0 {
            return Err(OptimizationError::InvalidOptions(
                "relative tolerance must be finite and non-negative".to_owned(),
            ));
        }
        if self.max_iterations == 0 {
            return Err(OptimizationError::InvalidOptions(
                "maximum iterations must be greater than zero".to_owned(),
            ));
        }
        Ok(())
    }

    /// Computes the step tolerance at coordinate `x`.
    #[must_use]
    pub fn step_tolerance(self, x: f64) -> f64 {
        self.abs_tolerance + self.rel_tolerance * x.abs()
    }
}

/// Result returned by a successful optimization operation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OptimizationResult {
    /// Coordinate of the located extremum.
    pub location: f64,
    /// Function value at `location`.
    pub value: f64,
    /// Number of iterations executed.
    pub iterations: usize,
    /// Total number of function evaluations performed.
    pub evaluations: usize,
    /// Whether the algorithm met the convergence tolerance.
    pub converged: bool,
}

/// Type of extremum located by bounded scanning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtremaKind {
    /// Local minimum.
    Minimum,
    /// Local maximum.
    Maximum,
}

/// An individual extremum point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Extremum {
    /// Coordinate where the extremum occurs.
    pub location: f64,
    /// Function value at `location`.
    pub value: f64,
    /// Whether this is a local minimum or maximum.
    pub kind: ExtremaKind,
    /// Number of refinement iterations performed.
    pub iterations: usize,
}

/// Configuration for finding multiple extrema in a bounded interval.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExtremaScanOptions {
    /// Number of uniformly spaced sample points.
    pub samples: usize,
    /// Options used to refine each located extremum.
    pub options: OptimizationOptions,
    /// Distance below which duplicate extrema are deduplicated.
    pub dedup_tolerance: f64,
}

impl Default for ExtremaScanOptions {
    fn default() -> Self {
        Self {
            samples: 1_024,
            options: OptimizationOptions::default(),
            dedup_tolerance: 1e-6,
        }
    }
}

impl ExtremaScanOptions {
    /// Validates scan configuration.
    pub fn validate(self) -> Result<(), OptimizationError> {
        if self.samples < 3 {
            return Err(OptimizationError::InvalidOptions(
                "extrema scan requires at least three sample points".to_owned(),
            ));
        }
        if !self.dedup_tolerance.is_finite() || self.dedup_tolerance <= 0.0 {
            return Err(OptimizationError::InvalidOptions(
                "extrema deduplication tolerance must be finite and positive".to_owned(),
            ));
        }
        self.options.validate()
    }
}

/// Result returned by a bounded multiple-extrema scan.
#[derive(Debug, Clone, PartialEq)]
pub struct ExtremaScanResult {
    /// Distinct extrema found in ascending order of coordinate location.
    pub extrema: Vec<Extremum>,
    /// Number of grid samples requested.
    pub samples: usize,
    /// Samples skipped due to undefined or non-finite values.
    pub skipped_samples: usize,
}

/// Errors reported during numerical optimization.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum OptimizationError {
    /// The algorithm configuration is invalid.
    #[error("invalid optimization options: {0}")]
    InvalidOptions(String),

    /// An input parameter or interval endpoint is invalid.
    #[error("invalid optimization input: {0}")]
    InvalidInput(String),

    /// Callback evaluation failed.
    #[error("{kind} evaluation failed at x={x}: {message}")]
    EvaluationFailed {
        /// Type of function evaluated.
        kind: &'static str,
        /// Evaluation coordinate.
        x: f64,
        /// Error message.
        message: String,
    },

    /// Callback returned a non-finite value.
    #[error("{kind} returned non-finite value {value} at x={x}")]
    NonFiniteValue {
        /// Type of function evaluated.
        kind: &'static str,
        /// Evaluation coordinate.
        x: f64,
        /// Non-finite value.
        value: f64,
    },

    /// The iteration limit was reached before convergence.
    #[error(
        "optimization did not converge after {iterations} iterations (x={estimate}, value={value})"
    )]
    DidNotConverge {
        /// Best estimate at termination.
        estimate: f64,
        /// Function value at estimate.
        value: f64,
        /// Number of iterations executed.
        iterations: usize,
    },

    /// The bracket did not contain an interior local extremum.
    #[error("endpoints [{left}, {right}] do not bracket an interior extremum")]
    NotBracketed {
        /// Left endpoint.
        left: f64,
        /// Right endpoint.
        right: f64,
    },
}

// -----------------------------------------------------------------------------
// Golden Section Search
// -----------------------------------------------------------------------------

/// Finds an extremum in `[a, b]` using golden section search with infallible callback.
pub fn golden_section_search<F>(
    function: F,
    a: f64,
    b: f64,
    options: OptimizationOptions,
) -> Result<OptimizationResult, OptimizationError>
where
    F: FnMut(f64) -> f64,
{
    let mut function = function;
    try_golden_section_search(|x| Ok::<f64, String>(function(x)), a, b, options)
}

/// Fallible variant of [`golden_section_search`].
pub fn try_golden_section_search<F, E>(
    mut function: F,
    mut a: f64,
    mut b: f64,
    options: OptimizationOptions,
) -> Result<OptimizationResult, OptimizationError>
where
    F: FnMut(f64) -> Result<f64, E>,
    E: Display,
{
    options.validate()?;
    ensure_finite_input(a, "left endpoint")?;
    ensure_finite_input(b, "right endpoint")?;
    if a > b {
        std::mem::swap(&mut a, &mut b);
    }
    if a == b {
        return Err(OptimizationError::InvalidInput(
            "endpoints must be distinct".to_owned(),
        ));
    }

    let is_minimize = options.goal == OptimizationGoal::Minimize;
    let invphi2 = (3.0 - 5.0_f64.sqrt()) / 2.0;
    let invphi = (5.0_f64.sqrt() - 1.0) / 2.0;

    let mut evaluations = 0;
    let mut x1 = a + invphi2 * (b - a);
    let mut x2 = a + invphi * (b - a);
    let mut f1 = evaluate_opt(&mut function, x1, &mut evaluations)?;
    let mut f2 = evaluate_opt(&mut function, x2, &mut evaluations)?;

    for iteration in 1..=options.max_iterations {
        let tol = options.step_tolerance((a + b) / 2.0);
        if (b - a).abs() <= tol * 2.0 {
            let (best_x, best_f) = if is_minimize {
                if f1 <= f2 { (x1, f1) } else { (x2, f2) }
            } else if f1 >= f2 {
                (x1, f1)
            } else {
                (x2, f2)
            };
            return Ok(OptimizationResult {
                location: best_x,
                value: best_f,
                iterations: iteration,
                evaluations,
                converged: true,
            });
        }

        let choose_left = if is_minimize { f1 < f2 } else { f1 > f2 };
        if choose_left {
            b = x2;
            x2 = x1;
            f2 = f1;
            x1 = a + invphi2 * (b - a);
            f1 = evaluate_opt(&mut function, x1, &mut evaluations)?;
        } else {
            a = x1;
            x1 = x2;
            f1 = f2;
            x2 = a + invphi * (b - a);
            f2 = evaluate_opt(&mut function, x2, &mut evaluations)?;
        }
    }

    let (best_x, best_f) = if is_minimize {
        if f1 <= f2 { (x1, f1) } else { (x2, f2) }
    } else if f1 >= f2 {
        (x1, f1)
    } else {
        (x2, f2)
    };

    Err(OptimizationError::DidNotConverge {
        estimate: best_x,
        value: best_f,
        iterations: options.max_iterations,
    })
}

// -----------------------------------------------------------------------------
// Brent's 1D Minimization
// -----------------------------------------------------------------------------

/// Finds an extremum in `[a, b]` using Brent's method with infallible callback.
pub fn brent_minimize<F>(
    function: F,
    a: f64,
    b: f64,
    options: OptimizationOptions,
) -> Result<OptimizationResult, OptimizationError>
where
    F: FnMut(f64) -> f64,
{
    let mut function = function;
    try_brent_minimize(|x| Ok::<f64, String>(function(x)), a, b, options)
}

/// Fallible variant of [`brent_minimize`].
pub fn try_brent_minimize<F, E>(
    mut function: F,
    mut a: f64,
    mut b: f64,
    options: OptimizationOptions,
) -> Result<OptimizationResult, OptimizationError>
where
    F: FnMut(f64) -> Result<f64, E>,
    E: Display,
{
    options.validate()?;
    ensure_finite_input(a, "left endpoint")?;
    ensure_finite_input(b, "right endpoint")?;
    if a > b {
        std::mem::swap(&mut a, &mut b);
    }
    if a == b {
        return Err(OptimizationError::InvalidInput(
            "endpoints must be distinct".to_owned(),
        ));
    }

    let is_maximize = options.goal == OptimizationGoal::Maximize;
    let sign_factor = if is_maximize { -1.0 } else { 1.0 };
    let c = (3.0 - 5.0_f64.sqrt()) / 2.0;

    let mut evaluations = 0;
    let mut x = a + c * (b - a);
    let mut w = x;
    let mut v = x;

    let fx_raw = evaluate_opt(&mut function, x, &mut evaluations)?;
    let mut fx = fx_raw * sign_factor;
    let mut fw = fx;
    let mut fv = fx;

    let mut d: f64 = 0.0;
    let mut e: f64 = 0.0;

    for iteration in 1..=options.max_iterations {
        let xm = 0.5 * (a + b);
        let tol1 = options.step_tolerance(x);
        let tol2 = 2.0 * tol1;

        if (x - xm).abs() <= (tol2 - 0.5 * (b - a)) {
            return Ok(OptimizationResult {
                location: x,
                value: fx * sign_factor,
                iterations: iteration,
                evaluations,
                converged: true,
            });
        }

        let mut p = 0.0;
        let mut q = 0.0;
        let mut r = 0.0;

        if e.abs() > tol1 {
            r = (x - w) * (fx - fv);
            q = (x - v) * (fx - fw);
            p = (x - v) * q - (x - w) * r;
            q = 2.0 * (q - r);
            if q > 0.0 {
                p = -p;
            } else {
                q = -q;
            }
            r = e;
            e = d;
        }

        if p.abs() < (0.5 * q * r).abs() && p > q * (a - x) && p < q * (b - x) {
            d = p / q;
            let u = x + d;
            if (u - a) < tol2 || (b - u) < tol2 {
                d = tol1.copysign(xm - x);
            }
        } else {
            e = if x >= xm { a - x } else { b - x };
            d = c * e;
        }

        let u = if d.abs() >= tol1 {
            x + d
        } else {
            x + tol1.copysign(d)
        };

        let fu_raw = evaluate_opt(&mut function, u, &mut evaluations)?;
        let fu = fu_raw * sign_factor;

        if fu <= fx {
            if u >= x {
                a = x;
            } else {
                b = x;
            }
            v = w;
            fv = fw;
            w = x;
            fw = fx;
            x = u;
            fx = fu;
        } else {
            if u < x {
                a = u;
            } else {
                b = u;
            }
            if fu <= fw || (w - x).abs() < f64::EPSILON {
                v = w;
                fv = fw;
                w = u;
                fw = fu;
            } else if fu <= fv || (v - x).abs() < f64::EPSILON || (v - w).abs() < f64::EPSILON {
                v = u;
                fv = fu;
            }
        }
    }

    Err(OptimizationError::DidNotConverge {
        estimate: x,
        value: fx * sign_factor,
        iterations: options.max_iterations,
    })
}

// -----------------------------------------------------------------------------
// Newton-Raphson 1D Optimization
// -----------------------------------------------------------------------------

/// Optimizes a 1D function using Newton-Raphson with 1st and 2nd derivatives.
pub fn newton_minimize<F, D1, D2>(
    function: F,
    first_derivative: D1,
    second_derivative: D2,
    initial_guess: f64,
    options: OptimizationOptions,
) -> Result<OptimizationResult, OptimizationError>
where
    F: FnMut(f64) -> f64,
    D1: FnMut(f64) -> f64,
    D2: FnMut(f64) -> f64,
{
    let mut function = function;
    let mut d1 = first_derivative;
    let mut d2 = second_derivative;
    try_newton_minimize(
        |x| Ok::<f64, String>(function(x)),
        |x| Ok::<f64, String>(d1(x)),
        |x| Ok::<f64, String>(d2(x)),
        initial_guess,
        options,
    )
}

/// Fallible variant of [`newton_minimize`].
pub fn try_newton_minimize<F, D1, D2, E>(
    mut function: F,
    mut first_derivative: D1,
    mut second_derivative: D2,
    initial_guess: f64,
    options: OptimizationOptions,
) -> Result<OptimizationResult, OptimizationError>
where
    F: FnMut(f64) -> Result<f64, E>,
    D1: FnMut(f64) -> Result<f64, E>,
    D2: FnMut(f64) -> Result<f64, E>,
    E: Display,
{
    options.validate()?;
    ensure_finite_input(initial_guess, "initial guess")?;

    let mut x = initial_guess;
    let mut evaluations = 0;
    let mut f_val = evaluate_opt(&mut function, x, &mut evaluations)?;

    for iteration in 1..=options.max_iterations {
        let d1_val = match first_derivative(x) {
            Ok(v) if v.is_finite() => v,
            Ok(v) => {
                return Err(OptimizationError::NonFiniteValue {
                    kind: "first derivative",
                    x,
                    value: v,
                });
            }
            Err(e) => {
                return Err(OptimizationError::EvaluationFailed {
                    kind: "first derivative",
                    x,
                    message: e.to_string(),
                });
            }
        };

        let tol = options.step_tolerance(x);
        if d1_val.abs() <= options.abs_tolerance {
            return Ok(OptimizationResult {
                location: x,
                value: f_val,
                iterations: iteration - 1,
                evaluations,
                converged: true,
            });
        }

        let d2_val = match second_derivative(x) {
            Ok(v) if v.is_finite() && v.abs() > 1e-14 => v,
            Ok(v) => {
                return Err(OptimizationError::InvalidInput(format!(
                    "second derivative too close to zero at x={x}: {v}"
                )));
            }
            Err(e) => {
                return Err(OptimizationError::EvaluationFailed {
                    kind: "second derivative",
                    x,
                    message: e.to_string(),
                });
            }
        };

        let step = d1_val / d2_val;
        let next_x = x - step;

        if !next_x.is_finite() {
            return Err(OptimizationError::NonFiniteValue {
                kind: "Newton iterate",
                x,
                value: next_x,
            });
        }

        let next_f = evaluate_opt(&mut function, next_x, &mut evaluations)?;
        if step.abs() <= tol {
            return Ok(OptimizationResult {
                location: next_x,
                value: next_f,
                iterations: iteration,
                evaluations,
                converged: true,
            });
        }

        x = next_x;
        f_val = next_f;
    }

    Err(OptimizationError::DidNotConverge {
        estimate: x,
        value: f_val,
        iterations: options.max_iterations,
    })
}

// -----------------------------------------------------------------------------
// Gradient Descent 1D with Backtracking Line Search
// -----------------------------------------------------------------------------

/// 1D Gradient descent with Armijo backtracking line search.
pub fn gradient_descent_1d<F, D>(
    function: F,
    derivative: D,
    initial_guess: f64,
    initial_step_size: f64,
    options: OptimizationOptions,
) -> Result<OptimizationResult, OptimizationError>
where
    F: FnMut(f64) -> f64,
    D: FnMut(f64) -> f64,
{
    let mut function = function;
    let mut derivative = derivative;
    try_gradient_descent_1d(
        |x| Ok::<f64, String>(function(x)),
        |x| Ok::<f64, String>(derivative(x)),
        initial_guess,
        initial_step_size,
        options,
    )
}

/// Fallible variant of [`gradient_descent_1d`].
pub fn try_gradient_descent_1d<F, D, E>(
    mut function: F,
    mut derivative: D,
    initial_guess: f64,
    initial_step_size: f64,
    options: OptimizationOptions,
) -> Result<OptimizationResult, OptimizationError>
where
    F: FnMut(f64) -> Result<f64, E>,
    D: FnMut(f64) -> Result<f64, E>,
    E: Display,
{
    options.validate()?;
    ensure_finite_input(initial_guess, "initial guess")?;
    if !initial_step_size.is_finite() || initial_step_size <= 0.0 {
        return Err(OptimizationError::InvalidInput(
            "initial step size must be positive and finite".to_owned(),
        ));
    }

    let is_maximize = options.goal == OptimizationGoal::Maximize;
    let sign_factor = if is_maximize { -1.0 } else { 1.0 };

    let mut x = initial_guess;
    let mut evaluations = 0;
    let fx_raw = evaluate_opt(&mut function, x, &mut evaluations)?;
    let mut fx = fx_raw * sign_factor;

    let alpha = 0.3;
    let beta = 0.5;

    for iteration in 1..=options.max_iterations {
        let grad_raw = match derivative(x) {
            Ok(v) if v.is_finite() => v,
            Ok(v) => {
                return Err(OptimizationError::NonFiniteValue {
                    kind: "derivative",
                    x,
                    value: v,
                });
            }
            Err(e) => {
                return Err(OptimizationError::EvaluationFailed {
                    kind: "derivative",
                    x,
                    message: e.to_string(),
                });
            }
        };
        let grad = grad_raw * sign_factor;

        let tol = options.step_tolerance(x);
        if grad.abs() <= options.abs_tolerance {
            return Ok(OptimizationResult {
                location: x,
                value: fx * sign_factor,
                iterations: iteration - 1,
                evaluations,
                converged: true,
            });
        }

        let direction = -grad;
        let mut step = initial_step_size;
        let mut step_accepted = false;

        for _ in 0..30 {
            let next_x = x + step * direction;
            if let Ok(next_f_raw) = evaluate_opt(&mut function, next_x, &mut evaluations) {
                let next_f = next_f_raw * sign_factor;
                if next_f <= fx + alpha * step * grad * direction {
                    let step_dist = (next_x - x).abs();
                    x = next_x;
                    fx = next_f;
                    step_accepted = true;

                    if step_dist <= tol {
                        return Ok(OptimizationResult {
                            location: x,
                            value: fx * sign_factor,
                            iterations: iteration,
                            evaluations,
                            converged: true,
                        });
                    }
                    break;
                }
            }
            step *= beta;
        }

        if !step_accepted {
            break;
        }
    }

    Ok(OptimizationResult {
        location: x,
        value: fx * sign_factor,
        iterations: options.max_iterations,
        evaluations,
        converged: false,
    })
}

// -----------------------------------------------------------------------------
// Bounded Multi-Extrema Interval Scanner
// -----------------------------------------------------------------------------

/// Finds all local extrema in interval `[left, right]` using infallible callback.
pub fn find_all_extrema<F>(
    function: F,
    left: f64,
    right: f64,
    options: ExtremaScanOptions,
) -> Result<ExtremaScanResult, OptimizationError>
where
    F: FnMut(f64) -> f64,
{
    let mut function = function;
    try_find_all_extrema(|x| Ok::<f64, String>(function(x)), left, right, options)
}

/// Fallible variant of [`find_all_extrema`].
pub fn try_find_all_extrema<F, E>(
    mut function: F,
    mut left: f64,
    mut right: f64,
    options: ExtremaScanOptions,
) -> Result<ExtremaScanResult, OptimizationError>
where
    F: FnMut(f64) -> Result<f64, E>,
    E: Display,
{
    options.validate()?;
    ensure_finite_input(left, "left endpoint")?;
    ensure_finite_input(right, "right endpoint")?;
    if left > right {
        std::mem::swap(&mut left, &mut right);
    }
    if left == right {
        return Err(OptimizationError::InvalidInput(
            "endpoints must be distinct".to_owned(),
        ));
    }

    let mut extrema = Vec::new();
    let mut skipped_samples = 0;
    let sample_denominator = (options.samples - 1) as f64;

    let mut prev2: Option<(f64, f64)> = None;
    let mut prev1: Option<(f64, f64)> = None;

    for index in 0..options.samples {
        let frac = index as f64 / sample_denominator;
        let x = if index + 1 == options.samples {
            right
        } else {
            left + (right - left) * frac
        };

        let val = match function(x) {
            Ok(v) if v.is_finite() => v,
            Ok(_) => {
                skipped_samples += 1;
                prev2 = None;
                prev1 = None;
                continue;
            }
            Err(e) => {
                return Err(OptimizationError::EvaluationFailed {
                    kind: "function",
                    x,
                    message: e.to_string(),
                });
            }
        };

        if let (Some((x0, y0)), Some((_x1, y1))) = (prev2, prev1) {
            let is_local_min = y1 < y0 && y1 < val;
            let is_local_max = y1 > y0 && y1 > val;

            if is_local_min {
                let opt = OptimizationOptions {
                    goal: OptimizationGoal::Minimize,
                    ..options.options
                };
                if let Ok(res) = try_brent_minimize(&mut function, x0, x, opt) {
                    push_extremum(
                        &mut extrema,
                        Extremum {
                            location: res.location,
                            value: res.value,
                            kind: ExtremaKind::Minimum,
                            iterations: res.iterations,
                        },
                        options.dedup_tolerance,
                    );
                }
            } else if is_local_max {
                let opt = OptimizationOptions {
                    goal: OptimizationGoal::Maximize,
                    ..options.options
                };
                if let Ok(res) = try_brent_minimize(&mut function, x0, x, opt) {
                    push_extremum(
                        &mut extrema,
                        Extremum {
                            location: res.location,
                            value: res.value,
                            kind: ExtremaKind::Maximum,
                            iterations: res.iterations,
                        },
                        options.dedup_tolerance,
                    );
                }
            }
        }

        prev2 = prev1;
        prev1 = Some((x, val));
    }

    extrema.sort_by(|a, b| a.location.total_cmp(&b.location));
    Ok(ExtremaScanResult {
        extrema,
        samples: options.samples,
        skipped_samples,
    })
}

// -----------------------------------------------------------------------------
// Helper functions
// -----------------------------------------------------------------------------

fn ensure_finite_input(value: f64, name: &'static str) -> Result<(), OptimizationError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(OptimizationError::InvalidInput(format!(
            "{name} must be finite"
        )))
    }
}

fn evaluate_opt<F, E>(
    function: &mut F,
    x: f64,
    evaluations: &mut usize,
) -> Result<f64, OptimizationError>
where
    F: FnMut(f64) -> Result<f64, E>,
    E: Display,
{
    *evaluations += 1;
    match function(x) {
        Ok(value) if value.is_finite() => Ok(value),
        Ok(value) => Err(OptimizationError::NonFiniteValue {
            kind: "function",
            x,
            value,
        }),
        Err(error) => Err(OptimizationError::EvaluationFailed {
            kind: "function",
            x,
            message: error.to_string(),
        }),
    }
}

fn push_extremum(extrema: &mut Vec<Extremum>, candidate: Extremum, dedup_tol: f64) {
    if let Some(existing) = extrema
        .iter_mut()
        .find(|e| (e.location - candidate.location).abs() <= dedup_tol && e.kind == candidate.kind)
    {
        if candidate.iterations < existing.iterations {
            *existing = candidate;
        }
    } else {
        extrema.push(candidate);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn golden_section_search_finds_minimum() {
        let res = golden_section_search(
            |x| (x - 2.0).powi(2) + 3.0,
            0.0,
            5.0,
            OptimizationOptions::default(),
        )
        .unwrap();

        assert!((res.location - 2.0).abs() < 1e-6);
        assert!((res.value - 3.0).abs() < 1e-6);
        assert!(res.converged);
    }

    #[test]
    fn golden_section_search_finds_maximum() {
        let options = OptimizationOptions {
            goal: OptimizationGoal::Maximize,
            ..OptimizationOptions::default()
        };
        let res = golden_section_search(|x| -(x - 1.0).powi(2) + 10.0, -2.0, 4.0, options).unwrap();

        assert!((res.location - 1.0).abs() < 1e-6);
        assert!((res.value - 10.0).abs() < 1e-6);
        assert!(res.converged);
    }

    #[test]
    fn brent_minimize_finds_minimum_fast() {
        let res = brent_minimize(
            |x| x.powi(4) - 2.0 * x.powi(2) + 1.0,
            0.5,
            2.0,
            OptimizationOptions::default(),
        )
        .unwrap();

        assert!((res.location - 1.0).abs() < 1e-6);
        assert!(res.value.abs() < 1e-6);
        assert!(res.converged);
    }

    #[test]
    fn newton_minimize_converges_quadratically() {
        let res = newton_minimize(
            |x| (x - 4.0).powi(2),
            |x| 2.0 * (x - 4.0),
            |_| 2.0,
            10.0,
            OptimizationOptions::default(),
        )
        .unwrap();

        assert!((res.location - 4.0).abs() < 1e-10);
        assert!(res.value.abs() < 1e-10);
        assert!(res.iterations <= 2);
    }

    #[test]
    fn gradient_descent_converges_to_optimum() {
        let res = gradient_descent_1d(
            |x| (x - 3.0).powi(2),
            |x| 2.0 * (x - 3.0),
            10.0,
            1.0,
            OptimizationOptions::default(),
        )
        .unwrap();

        assert!((res.location - 3.0).abs() < 1e-5);
    }

    #[test]
    fn find_all_extrema_identifies_all_peaks_and_troughs() {
        let res = find_all_extrema(
            |x| x.sin(),
            0.0,
            std::f64::consts::TAU,
            ExtremaScanOptions::default(),
        )
        .unwrap();

        assert_eq!(res.extrema.len(), 2);
        assert_eq!(res.extrema[0].kind, ExtremaKind::Maximum);
        assert!((res.extrema[0].location - std::f64::consts::FRAC_PI_2).abs() < 1e-5);
        assert!((res.extrema[0].value - 1.0).abs() < 1e-5);

        assert_eq!(res.extrema[1].kind, ExtremaKind::Minimum);
        assert!((res.extrema[1].location - 3.0 * std::f64::consts::FRAC_PI_2).abs() < 1e-5);
        assert!((res.extrema[1].value - (-1.0)).abs() < 1e-5);
    }
}
