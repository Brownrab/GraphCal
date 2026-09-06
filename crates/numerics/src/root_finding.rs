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

/// Configuration for finding multiple real roots in a bounded interval.
///
/// The interval is sampled on a uniform initial grid. Sign-changing subintervals are
/// refined with Brent's method, while local extrema are checked for a possible
/// repeated root. Adaptive subdivision can further refine high-variation intervals.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RootScanOptions {
    /// Number of uniformly spaced sample points, including both endpoints.
    pub samples: usize,
    /// Configuration used to refine each root candidate.
    pub root_options: RootFindingOptions,
    /// Absolute distance below which two estimates represent the same root.
    pub dedup_tolerance: f64,
    /// Maximum recursive subdivision depth for adaptive refinement.
    pub max_subdivision_depth: usize,
    /// Whether to adaptively subdivide subintervals with high variation or turning points.
    pub adaptive: bool,
}

impl Default for RootScanOptions {
    fn default() -> Self {
        Self {
            samples: 1_024,
            root_options: RootFindingOptions::default(),
            dedup_tolerance: 1e-8,
            max_subdivision_depth: 5,
            adaptive: true,
        }
    }
}

impl RootScanOptions {
    fn validate(self) -> Result<(), RootFindingError> {
        if self.samples < 3 {
            return Err(RootFindingError::InvalidOptions(
                "root scan requires at least three sample points".to_owned(),
            ));
        }
        if !self.dedup_tolerance.is_finite() || self.dedup_tolerance <= 0.0 {
            return Err(RootFindingError::InvalidOptions(
                "root deduplication tolerance must be finite and greater than zero".to_owned(),
            ));
        }
        self.root_options.validate()
    }
}

/// Classification of a detected function discontinuity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscontinuityKind {
    /// Vertical asymptote / pole (diverges to infinity with opposite signs).
    Pole,
    /// Jump / step discontinuity (finite jump without crossing through zero).
    Jump,
    /// Non-finite or undefined value (e.g. division by zero, NaN).
    Undefined,
}

/// A detected discontinuity in a scanned interval.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Discontinuity {
    /// Coordinate where the discontinuity occurs.
    pub location: f64,
    /// Classification of the discontinuity.
    pub kind: DiscontinuityKind,
}

/// Result returned by a bounded multiple-root scan.
#[derive(Debug, Clone, PartialEq)]
pub struct RootScanResult {
    /// Distinct real roots found in ascending order.
    pub roots: Vec<RootResult>,
    /// Number of grid samples requested by the caller.
    pub samples: usize,
    /// Grid samples skipped because the function was undefined or non-finite.
    pub skipped_samples: usize,
    /// Discontinuities detected during the scan.
    pub discontinuities: Vec<Discontinuity>,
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
    /// Secant encountered identical function values at consecutive estimates.
    #[error(
        "secant denominator is zero at x0={first}, x1={second} during iteration {iteration}: f(x0)={first_value}, f(x1)={second_value}"
    )]
    ZeroSecantDenominator {
        /// First of the two current estimates.
        first: f64,
        /// Second of the two current estimates.
        second: f64,
        /// Function value at `first`.
        first_value: f64,
        /// Function value at `second`.
        second_value: f64,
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

/// Finds a root with the secant method using an infallible callback.
///
/// Unlike Newton-Raphson, the secant method estimates the derivative from two
/// initial estimates and therefore does not require an explicit derivative.
/// It is not bracketed and can fail when two consecutive function values are
/// identical.
///
/// Use [`try_secant`] when evaluating the function can fail.
///
/// # Examples
///
/// ```
/// use graphcalc_numerics::{RootFindingOptions, secant};
///
/// let result = secant(
///     |x| x.cos() - x,
///     0.0,
///     1.0,
///     RootFindingOptions::default(),
/// )
/// .unwrap();
/// assert!((result.root - 0.739_085_133_2).abs() < 1e-9);
/// ```
pub fn secant<F>(
    function: F,
    first: f64,
    second: f64,
    options: RootFindingOptions,
) -> Result<RootResult, RootFindingError>
where
    F: FnMut(f64) -> f64,
{
    let mut function = function;
    try_secant(|x| Ok::<f64, String>(function(x)), first, second, options)
}

/// Finds a root with the secant method using a fallible callback.
///
/// The update is `x[n+1] = x[n] - f(x[n]) * (x[n] - x[n-1]) /
/// (f(x[n]) - f(x[n-1]))`. Convergence is accepted when either the residual
/// or the estimate step is within the configured tolerance.
pub fn try_secant<F, FunctionError>(
    mut function: F,
    first: f64,
    second: f64,
    options: RootFindingOptions,
) -> Result<RootResult, RootFindingError>
where
    F: FnMut(f64) -> Result<f64, FunctionError>,
    FunctionError: Display,
{
    options.validate()?;
    ensure_finite_input(first, "first secant estimate")?;
    ensure_finite_input(second, "second secant estimate")?;
    if first == second {
        return Err(RootFindingError::InvalidInput(
            "secant estimates must be distinct".to_owned(),
        ));
    }

    let mut previous = first;
    let mut previous_value = evaluate(&mut function, previous, "function")?;
    if previous_value.abs() <= options.residual_tolerance {
        return Ok(RootResult {
            root: previous,
            residual: previous_value,
            iterations: 0,
        });
    }

    let mut current = second;
    let mut current_value = evaluate(&mut function, current, "function")?;
    if current_value.abs() <= options.residual_tolerance {
        return Ok(RootResult {
            root: current,
            residual: current_value,
            iterations: 0,
        });
    }

    for iteration in 1..=options.max_iterations {
        let denominator = current_value - previous_value;
        if denominator == 0.0 {
            return Err(RootFindingError::ZeroSecantDenominator {
                first: previous,
                second: current,
                first_value: previous_value,
                second_value: current_value,
                iteration,
            });
        }

        let next = current - current_value * (current - previous) / denominator;
        if !next.is_finite() {
            return Err(RootFindingError::NonFiniteValue {
                kind: "secant iterate",
                x: current,
                value: next,
            });
        }

        let next_value = evaluate(&mut function, next, "function")?;
        let step = (next - current).abs();
        if next_value.abs() <= options.residual_tolerance || step <= options.step_tolerance(next) {
            return Ok(RootResult {
                root: next,
                residual: next_value,
                iterations: iteration,
            });
        }

        previous = current;
        previous_value = current_value;
        current = next;
        current_value = next_value;
    }

    Err(RootFindingError::DidNotConverge {
        estimate: current,
        residual: current_value.abs(),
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

/// Finds a sign-changing root with Brent's method using an infallible callback.
///
/// Brent's method keeps a valid bracket like bisection, while using secant or
/// inverse quadratic interpolation steps when they are safe. It is generally
/// the preferred method when a sign-changing interval is known.
///
/// Use [`try_brent`] when evaluating the function can fail.
///
/// # Examples
///
/// ```
/// use graphcalc_numerics::{RootFindingOptions, brent};
///
/// let result = brent(
///     |x| x.exp() - 2.0,
///     0.0,
///     1.0,
///     RootFindingOptions::default(),
/// )
/// .unwrap();
/// assert!((result.root - 2.0_f64.ln()).abs() < 1e-9);
/// ```
pub fn brent<F>(
    function: F,
    left: f64,
    right: f64,
    options: RootFindingOptions,
) -> Result<RootResult, RootFindingError>
where
    F: FnMut(f64) -> f64,
{
    let mut function = function;
    try_brent(|x| Ok::<f64, String>(function(x)), left, right, options)
}

/// Finds a sign-changing root with Brent's method using a fallible callback.
///
/// The endpoints may be supplied in either order. The method safeguards every
/// interpolation step with a bisection fallback, so the active interval keeps
/// bracketing a root unless evaluating the callback fails.
pub fn try_brent<F, FunctionError>(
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
    ensure_finite_interval(left, right, "Brent interval")?;

    let mut a = left;
    let mut b = right;
    let mut fa = evaluate(&mut function, a, "function")?;
    if fa.abs() <= options.residual_tolerance {
        return Ok(RootResult {
            root: a,
            residual: fa,
            iterations: 0,
        });
    }

    let mut fb = evaluate(&mut function, b, "function")?;
    if fb.abs() <= options.residual_tolerance {
        return Ok(RootResult {
            root: b,
            residual: fb,
            iterations: 0,
        });
    }

    if a == b {
        return Err(RootFindingError::InvalidInput(
            "Brent endpoints must be distinct".to_owned(),
        ));
    }
    if have_same_sign(fa, fb) {
        return Err(RootFindingError::NotBracketed {
            left: a,
            right: b,
            left_value: fa,
            right_value: fb,
        });
    }

    let mut c = b;
    let mut fc = fb;
    let mut d = b - a;
    let mut e = d;

    for iteration in 1..=options.max_iterations {
        if have_same_sign(fb, fc) {
            c = a;
            fc = fa;
            d = b - a;
            e = d;
        }

        if fc.abs() < fb.abs() {
            let old_b = b;
            let old_c = c;
            let old_fb = fb;
            let old_fc = fc;
            a = old_b;
            b = old_c;
            c = old_b;
            fa = old_fb;
            fb = old_fc;
            fc = old_fb;
        }

        let tolerance = options.step_tolerance(b);
        let midpoint_step = midpoint(b, c) - b;
        if fb.abs() <= options.residual_tolerance || midpoint_step.abs() <= tolerance {
            return Ok(RootResult {
                root: b,
                residual: fb,
                iterations: iteration,
            });
        }

        let mut use_interpolation = false;
        if e.abs() >= tolerance && fa.abs() > fb.abs() {
            let ratio = fb / fa;
            let (mut numerator, mut denominator) = if a == c {
                (2.0 * midpoint_step * ratio, 1.0 - ratio)
            } else {
                let first_ratio = fa / fc;
                let second_ratio = fb / fc;
                (
                    ratio
                        * (2.0 * midpoint_step * first_ratio * (first_ratio - second_ratio)
                            - (b - a) * (second_ratio - 1.0)),
                    (first_ratio - 1.0) * (second_ratio - 1.0) * (ratio - 1.0),
                )
            };

            if numerator > 0.0 {
                denominator = -denominator;
            } else {
                numerator = -numerator;
            }

            let first_bound = 3.0 * midpoint_step * denominator - (tolerance * denominator).abs();
            let second_bound = (e * denominator).abs();
            if numerator.is_finite()
                && denominator.is_finite()
                && denominator != 0.0
                && first_bound.is_finite()
                && second_bound.is_finite()
                && 2.0 * numerator < first_bound.min(second_bound)
            {
                e = d;
                d = numerator / denominator;
                use_interpolation = true;
            }
        }

        if !use_interpolation {
            d = midpoint_step;
            e = midpoint_step;
        }

        a = b;
        fa = fb;
        let step = if d.abs() > tolerance {
            d
        } else {
            tolerance.copysign(midpoint_step)
        };
        b += step;
        if !b.is_finite() {
            return Err(RootFindingError::NonFiniteValue {
                kind: "Brent iterate",
                x: a,
                value: b,
            });
        }
        fb = evaluate(&mut function, b, "function")?;
    }

    Err(RootFindingError::DidNotConverge {
        estimate: b,
        residual: fb.abs(),
        iterations: options.max_iterations,
    })
}

/// Finds distinct real roots in a bounded interval using an infallible callback.
///
/// The interval is sampled uniformly, then each sign-changing subinterval is
/// refined with Brent's method. A local quadratic model also checks sampled
/// extrema for repeated roots. Non-finite sample values are skipped and
/// reported in [`RootScanResult::skipped_samples`]. The method cannot prove
/// that every root of an arbitrarily oscillatory or discontinuous function was
/// sampled; increase [`RootScanOptions::samples`] for a denser scan.
///
/// Use [`try_find_all_roots`] when evaluation failures should be preserved.
pub fn find_all_roots<F>(
    function: F,
    left: f64,
    right: f64,
    options: RootScanOptions,
) -> Result<RootScanResult, RootFindingError>
where
    F: FnMut(f64) -> f64,
{
    let mut function = function;
    try_find_all_roots(|x| Ok::<f64, String>(function(x)), left, right, options)
}

/// Finds distinct real roots in a bounded interval using a fallible callback.
///
/// Callback errors are returned immediately. Non-finite callback values are
/// treated as undefined grid samples, which prevents the scanner from
/// bracketing across that sampled discontinuity.
pub fn try_find_all_roots<F, FunctionError>(
    mut function: F,
    mut left: f64,
    mut right: f64,
    options: RootScanOptions,
) -> Result<RootScanResult, RootFindingError>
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
    ensure_finite_interval(left, right, "root scan interval")?;
    if left == right {
        return Err(RootFindingError::InvalidInput(
            "root scan endpoints must be distinct".to_owned(),
        ));
    }

    let mut roots = Vec::new();
    let mut discontinuities = Vec::new();
    let mut skipped_samples = 0;
    let mut previous_previous: Option<(f64, f64)> = None;
    let mut previous: Option<(f64, f64)> = None;
    let sample_denominator = (options.samples - 1) as f64;

    for index in 0..options.samples {
        let fraction = index as f64 / sample_denominator;
        let x = if index + 1 == options.samples {
            right
        } else {
            left + (right - left) * fraction
        };
        let value = match evaluate_scan(&mut function, x) {
            Ok(Some(value)) => value,
            Ok(None) => {
                skipped_samples += 1;
                push_discontinuity(
                    &mut discontinuities,
                    Discontinuity {
                        location: x,
                        kind: DiscontinuityKind::Undefined,
                    },
                    options.dedup_tolerance,
                );
                previous_previous = None;
                previous = None;
                continue;
            }
            Err(error) => return Err(error),
        };

        if value.abs() <= options.root_options.residual_tolerance {
            push_root(
                &mut roots,
                RootResult {
                    root: x,
                    residual: value,
                    iterations: 0,
                },
                options,
            );
        }

        if let Some((previous_x, previous_value)) = previous {
            if previous_value.abs() > options.root_options.residual_tolerance
                && value.abs() > options.root_options.residual_tolerance
                && !have_same_sign(previous_value, value)
            {
                refine_bracket(
                    &mut function,
                    previous_x,
                    x,
                    previous_value,
                    value,
                    options,
                    &mut roots,
                    &mut discontinuities,
                )?;
            }

            if options.adaptive
                && options.max_subdivision_depth > 0
                && (have_same_sign(previous_value, value)
                    || previous_value.abs() <= options.root_options.residual_tolerance
                    || value.abs() <= options.root_options.residual_tolerance)
            {
                adaptive_scan_subinterval(
                    &mut function,
                    previous_x,
                    previous_value,
                    x,
                    value,
                    1,
                    options,
                    &mut roots,
                    &mut discontinuities,
                    &mut skipped_samples,
                )?;
            }
        }

        if let (Some(before), Some(middle)) = (previous_previous, previous)
            && middle.1.abs() <= before.1.abs()
            && middle.1.abs() <= value.abs()
            && let Some(vertex) = quadratic_vertex(before, middle, (x, value))
        {
            match evaluate_scan(&mut function, vertex) {
                Ok(Some(vertex_value))
                    if vertex_value.abs() <= options.root_options.residual_tolerance =>
                {
                    push_root(
                        &mut roots,
                        RootResult {
                            root: vertex,
                            residual: vertex_value,
                            iterations: 0,
                        },
                        options,
                    );
                }
                Ok(Some(_)) | Ok(None) => {}
                Err(error) => return Err(error),
            }
        }

        previous_previous = previous;
        previous = Some((x, value));
    }

    roots.sort_by(|left, right| left.root.total_cmp(&right.root));
    discontinuities.sort_by(|left, right| left.location.total_cmp(&right.location));
    Ok(RootScanResult {
        roots,
        samples: options.samples,
        skipped_samples,
        discontinuities,
    })
}

#[allow(clippy::too_many_arguments)]
fn refine_bracket<F, E>(
    function: &mut F,
    x0: f64,
    x1: f64,
    y0: f64,
    y1: f64,
    options: RootScanOptions,
    roots: &mut Vec<RootResult>,
    discontinuities: &mut Vec<Discontinuity>,
) -> Result<(), RootFindingError>
where
    F: FnMut(f64) -> Result<f64, E>,
    E: Display,
{
    match try_brent(function, x0, x1, options.root_options) {
        Ok(result) if result.residual.abs() <= options.root_options.residual_tolerance => {
            push_root(roots, result, options);
        }
        Ok(result) => {
            let kind = if y0.abs() > 10.0 && y1.abs() > 10.0 {
                DiscontinuityKind::Pole
            } else {
                DiscontinuityKind::Jump
            };
            push_discontinuity(
                discontinuities,
                Discontinuity {
                    location: result.root,
                    kind,
                },
                options.dedup_tolerance,
            );
        }
        Err(RootFindingError::NonFiniteValue { x, .. }) => {
            push_discontinuity(
                discontinuities,
                Discontinuity {
                    location: x,
                    kind: DiscontinuityKind::Pole,
                },
                options.dedup_tolerance,
            );
        }
        Err(error @ RootFindingError::EvaluationFailed { .. }) => return Err(error),
        Err(_) => {
            let kind = if y0.abs() > 10.0 && y1.abs() > 10.0 {
                DiscontinuityKind::Pole
            } else {
                DiscontinuityKind::Jump
            };
            push_discontinuity(
                discontinuities,
                Discontinuity {
                    location: 0.5 * (x0 + x1),
                    kind,
                },
                options.dedup_tolerance,
            );
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn adaptive_scan_subinterval<F, E>(
    function: &mut F,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    depth: usize,
    options: RootScanOptions,
    roots: &mut Vec<RootResult>,
    discontinuities: &mut Vec<Discontinuity>,
    skipped_samples: &mut usize,
) -> Result<(), RootFindingError>
where
    F: FnMut(f64) -> Result<f64, E>,
    E: Display,
{
    if depth >= options.max_subdivision_depth || (x1 - x0).abs() <= options.dedup_tolerance {
        return Ok(());
    }

    let xm = 0.5 * (x0 + x1);
    let ym = match evaluate_scan(function, xm)? {
        Some(val) => val,
        None => {
            *skipped_samples += 1;
            push_discontinuity(
                discontinuities,
                Discontinuity {
                    location: xm,
                    kind: DiscontinuityKind::Undefined,
                },
                options.dedup_tolerance,
            );
            return Ok(());
        }
    };

    if ym.abs() <= options.root_options.residual_tolerance {
        push_root(
            roots,
            RootResult {
                root: xm,
                residual: ym,
                iterations: 0,
            },
            options,
        );
    }

    // Left half
    if !have_same_sign(y0, ym)
        && y0.abs() > options.root_options.residual_tolerance
        && ym.abs() > options.root_options.residual_tolerance
    {
        refine_bracket(function, x0, xm, y0, ym, options, roots, discontinuities)?;
    } else {
        adaptive_scan_subinterval(
            function,
            x0,
            y0,
            xm,
            ym,
            depth + 1,
            options,
            roots,
            discontinuities,
            skipped_samples,
        )?;
    }

    // Right half
    if !have_same_sign(ym, y1)
        && ym.abs() > options.root_options.residual_tolerance
        && y1.abs() > options.root_options.residual_tolerance
    {
        refine_bracket(function, xm, x1, ym, y1, options, roots, discontinuities)?;
    } else {
        adaptive_scan_subinterval(
            function,
            xm,
            ym,
            x1,
            y1,
            depth + 1,
            options,
            roots,
            discontinuities,
            skipped_samples,
        )?;
    }

    Ok(())
}

fn push_discontinuity(
    discontinuities: &mut Vec<Discontinuity>,
    candidate: Discontinuity,
    tolerance: f64,
) {
    if !discontinuities
        .iter()
        .any(|d| (d.location - candidate.location).abs() <= tolerance)
    {
        discontinuities.push(candidate);
    }
}

fn evaluate_scan<F, E>(function: &mut F, x: f64) -> Result<Option<f64>, RootFindingError>
where
    F: FnMut(f64) -> Result<f64, E>,
    E: Display,
{
    match function(x) {
        Ok(value) if value.is_finite() => Ok(Some(value)),
        Ok(_) => Ok(None),
        Err(error) => Err(RootFindingError::EvaluationFailed {
            kind: "function",
            x,
            message: error.to_string(),
        }),
    }
}

fn push_root(roots: &mut Vec<RootResult>, candidate: RootResult, options: RootScanOptions) {
    let tolerance = options
        .dedup_tolerance
        .max(options.root_options.step_tolerance(candidate.root));
    if let Some(existing) = roots
        .iter_mut()
        .find(|existing| (existing.root - candidate.root).abs() <= tolerance)
    {
        if candidate.residual.abs() < existing.residual.abs()
            || (candidate.residual.abs() == existing.residual.abs()
                && candidate.iterations < existing.iterations)
        {
            *existing = candidate;
        }
    } else {
        roots.push(candidate);
    }
}

fn quadratic_vertex(before: (f64, f64), middle: (f64, f64), after: (f64, f64)) -> Option<f64> {
    let (before_x, before_value) = before;
    let (middle_x, middle_value) = middle;
    let (after_x, after_value) = after;
    let left_width = middle_x - before_x;
    let right_width = after_x - middle_x;
    if left_width <= 0.0 || right_width <= 0.0 {
        return None;
    }

    let left_slope = (middle_value - before_value) / left_width;
    let right_slope = (after_value - middle_value) / right_width;
    let quadratic = (right_slope - left_slope) / (after_x - before_x);
    if !quadratic.is_finite() || quadratic == 0.0 {
        return None;
    }

    let linear = left_slope - quadratic * (before_x - middle_x);
    let vertex = middle_x - linear / (2.0 * quadratic);
    if vertex.is_finite() && (before_x..=after_x).contains(&vertex) {
        Some(vertex)
    } else {
        None
    }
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

fn ensure_finite_interval(left: f64, right: f64, name: &str) -> Result<(), RootFindingError> {
    if (right - left).is_finite() {
        Ok(())
    } else {
        Err(RootFindingError::InvalidInput(format!(
            "{name} width must be finite"
        )))
    }
}

fn have_same_sign(left: f64, right: f64) -> bool {
    (left > 0.0 && right > 0.0) || (left < 0.0 && right < 0.0)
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
    fn secant_finds_cosine_fixed_point() {
        let result = secant(|x| x.cos() - x, 0.0, 1.0, RootFindingOptions::default()).unwrap();

        assert!((result.root - 0.739_085_133_2).abs() < 1e-9);
        assert!(result.residual.abs() < 1e-10);
        assert!(result.iterations > 0);
    }

    #[test]
    fn secant_reports_identical_function_values() {
        let error = secant(|x| x * x + 1.0, -1.0, 1.0, RootFindingOptions::default()).unwrap_err();

        assert!(matches!(
            error,
            RootFindingError::ZeroSecantDenominator { .. }
        ));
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
    fn brent_finds_square_root() {
        let result = brent(|x| x * x - 2.0, 0.0, 2.0, RootFindingOptions::default()).unwrap();

        assert!((result.root - 2.0_f64.sqrt()).abs() < 1e-9);
        assert!(result.residual.abs() < 1e-10);
        assert!(result.iterations < 20);
    }

    #[test]
    fn brent_rejects_unbracketed_interval() {
        let error = brent(|x| x * x + 1.0, -1.0, 1.0, RootFindingOptions::default()).unwrap_err();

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

    #[test]
    fn root_scan_finds_distinct_sign_changing_roots() {
        let result = find_all_roots(
            |x| (x + 1.75) * (x - 0.35) * (x - 2.2),
            -3.0,
            3.0,
            RootScanOptions {
                samples: 257,
                ..RootScanOptions::default()
            },
        )
        .unwrap();

        let roots: Vec<_> = result.roots.iter().map(|root| root.root).collect();
        assert_eq!(roots.len(), 3);
        for (root, expected) in roots.into_iter().zip([-1.75, 0.35, 2.2]) {
            assert!((root - expected).abs() < 1e-8);
        }
        assert_eq!(result.skipped_samples, 0);
    }

    #[test]
    fn root_scan_detects_a_repeated_root_between_samples() {
        let result = find_all_roots(
            |x| (x - 0.17).powi(2),
            -1.0,
            1.0,
            RootScanOptions {
                samples: 100,
                ..RootScanOptions::default()
            },
        )
        .unwrap();

        assert_eq!(result.roots.len(), 1);
        assert!((result.roots[0].root - 0.17).abs() < 1e-9);
        assert!(result.roots[0].residual.abs() < 1e-10);
    }

    #[test]
    fn root_scan_skips_undefined_grid_samples() {
        let result = find_all_roots(
            |x| if x <= 0.0 { f64::NAN } else { x.ln() },
            -1.0,
            2.0,
            RootScanOptions {
                samples: 151,
                ..RootScanOptions::default()
            },
        )
        .unwrap();

        assert!(result.skipped_samples > 0);
        assert!(
            result
                .roots
                .iter()
                .any(|root| (root.root - 1.0).abs() < 1e-9)
        );
    }

    #[test]
    fn root_scan_rejects_discontinuity_as_a_root() {
        let result = find_all_roots(
            |x| 1.0 / x,
            -1.0,
            1.0,
            RootScanOptions {
                samples: 100,
                ..RootScanOptions::default()
            },
        )
        .unwrap();

        assert!(result.roots.is_empty());
    }

    #[test]
    fn fallible_root_scan_preserves_callback_errors() {
        let error = try_find_all_roots(
            |x| {
                if x < 0.0 {
                    Err("outside domain")
                } else {
                    Ok(x - 0.5)
                }
            },
            -1.0,
            1.0,
            RootScanOptions::default(),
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

    #[test]
    fn root_scan_classifies_poles_and_jumps() {
        let result = find_all_roots(
            |x| 1.0 / (x - 0.5),
            -1.0,
            1.0,
            RootScanOptions {
                samples: 50,
                ..RootScanOptions::default()
            },
        )
        .unwrap();

        assert!(result.roots.is_empty());
        assert!(!result.discontinuities.is_empty());
        assert!(
            result
                .discontinuities
                .iter()
                .any(|d| (d.location - 0.5).abs() < 0.1 && d.kind == DiscontinuityKind::Pole)
        );
    }

    #[test]
    fn root_scan_adaptive_subdivision_finds_degree_5_polynomial_roots() {
        // Degree 5 polynomial: (x + 2)(x - 0.5)(x - 1)(x - 1.05)(x - 3) = 0
        let poly = |x: f64| (x + 2.0) * (x - 0.5) * (x - 1.0) * (x - 1.05) * (x - 3.0);
        let result = find_all_roots(
            poly,
            -3.0,
            4.0,
            RootScanOptions {
                samples: 50,
                adaptive: true,
                max_subdivision_depth: 6,
                ..RootScanOptions::default()
            },
        )
        .unwrap();

        assert_eq!(result.roots.len(), 5);
        let expected = [-2.0, 0.5, 1.0, 1.05, 3.0];
        for (root, exp) in result.roots.iter().zip(expected) {
            assert!((root.root - exp).abs() < 1e-6);
        }
    }
}
