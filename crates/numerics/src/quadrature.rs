//! Numerical quadrature (definite integration) algorithms.
//!
//! This module provides composite Newton-Cotes rules (trapezoid, Simpson 1/3),
//! fixed-order Gauss-Legendre quadrature, and adaptive Simpson's quadrature with
//! Richardson extrapolation and local error estimation.
//!
//! Fallible variants are provided so expression evaluators can propagate errors
//! cleanly without panics.

use std::fmt::Display;

use thiserror::Error;

/// Configuration options for adaptive numerical quadrature.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QuadratureOptions {
    /// Absolute error tolerance for the integral approximation.
    pub abs_tolerance: f64,
    /// Relative error tolerance for the integral approximation.
    pub rel_tolerance: f64,
    /// Maximum number of integrand evaluations before returning an error.
    pub max_evaluations: usize,
    /// Maximum recursive subdivision depth.
    pub max_depth: usize,
}

impl Default for QuadratureOptions {
    fn default() -> Self {
        Self {
            abs_tolerance: 1e-10,
            rel_tolerance: 1e-8,
            max_evaluations: 20_000,
            max_depth: 50,
        }
    }
}

impl QuadratureOptions {
    /// Validates configuration parameters.
    pub fn validate(self) -> Result<(), QuadratureError> {
        if !self.abs_tolerance.is_finite() || self.abs_tolerance <= 0.0 {
            return Err(QuadratureError::InvalidOptions(
                "absolute tolerance must be finite and positive".to_owned(),
            ));
        }
        if !self.rel_tolerance.is_finite() || self.rel_tolerance < 0.0 {
            return Err(QuadratureError::InvalidOptions(
                "relative tolerance must be finite and non-negative".to_owned(),
            ));
        }
        if self.max_evaluations < 5 {
            return Err(QuadratureError::InvalidOptions(
                "max_evaluations must be at least 5".to_owned(),
            ));
        }
        if self.max_depth == 0 {
            return Err(QuadratureError::InvalidOptions(
                "max_depth must be greater than zero".to_owned(),
            ));
        }
        Ok(())
    }
}

/// Diagnostic result returned by a successful numerical quadrature operation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QuadratureResult {
    /// Approximated definite integral value.
    pub value: f64,
    /// Estimated upper bound on the absolute error.
    pub estimated_error: f64,
    /// Total number of integrand evaluations performed.
    pub evaluations: usize,
    /// Number of interval subdivisions performed.
    pub subdivisions: usize,
}

/// Errors returned during numerical quadrature.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum QuadratureError {
    /// The specified quadrature options are invalid.
    #[error("invalid options: {0}")]
    InvalidOptions(String),

    /// The integration interval is invalid (e.g. non-finite bounds).
    #[error("invalid interval [{start}, {end}]: {reason}")]
    InvalidInterval {
        /// Interval start.
        start: f64,
        /// Interval end.
        end: f64,
        /// Reason for failure.
        reason: String,
    },

    /// The integrand evaluated to NaN or infinity.
    #[error("non-finite function value {value} at x = {x}")]
    NonFiniteValue {
        /// Evaluation coordinate.
        x: f64,
        /// Non-finite value.
        value: f64,
    },

    /// The integrand callback reported an error.
    #[error("function evaluation failed at x = {x}: {message}")]
    EvaluationFailed {
        /// Coordinate where evaluation failed.
        x: f64,
        /// Error message.
        message: String,
    },

    /// Maximum function evaluation budget was exceeded during adaptive refinement.
    #[error(
        "maximum evaluations ({evaluations}) exceeded; partial value {partial_value}, estimated error {estimated_error}"
    )]
    MaxEvaluationsExceeded {
        /// Number of evaluations performed.
        evaluations: usize,
        /// Incomplete sum.
        partial_value: f64,
        /// Error estimate at termination.
        estimated_error: f64,
    },
}

// -----------------------------------------------------------------------------
// Composite Trapezoidal Rule
// -----------------------------------------------------------------------------

/// Approximates the definite integral using the composite trapezoidal rule.
///
/// # Examples
///
/// ```
/// use graphcalc_numerics::trapezoid;
///
/// let result = trapezoid(|x| x * x, 0.0, 1.0, 100).unwrap();
/// assert!((result - 1.0 / 3.0).abs() < 1e-4);
/// ```
pub fn trapezoid<F>(function: F, a: f64, b: f64, intervals: usize) -> Result<f64, QuadratureError>
where
    F: FnMut(f64) -> f64,
{
    let mut function = function;
    try_trapezoid(
        |x| Ok::<f64, std::convert::Infallible>(function(x)),
        a,
        b,
        intervals,
    )
}

/// Fallible variant of [`trapezoid`].
pub fn try_trapezoid<F, E>(
    mut function: F,
    a: f64,
    b: f64,
    intervals: usize,
) -> Result<f64, QuadratureError>
where
    F: FnMut(f64) -> Result<f64, E>,
    E: Display,
{
    validate_interval(a, b)?;
    if intervals == 0 {
        return Err(QuadratureError::InvalidOptions(
            "intervals must be at least 1".to_owned(),
        ));
    }
    if (a - b).abs() < f64::EPSILON {
        return Ok(0.0);
    }

    let h = (b - a) / intervals as f64;
    let mut sum = 0.5 * (eval_finite(&mut function, a)? + eval_finite(&mut function, b)?);

    for i in 1..intervals {
        let x = a + i as f64 * h;
        sum += eval_finite(&mut function, x)?;
    }

    Ok(sum * h)
}

// -----------------------------------------------------------------------------
// Composite Simpson's 1/3 Rule
// -----------------------------------------------------------------------------

/// Approximates the definite integral using composite Simpson's 1/3 rule.
///
/// `intervals` must be an even positive integer (or it is bumped to the next even number).
///
/// # Examples
///
/// ```
/// use graphcalc_numerics::simpson;
///
/// let result = simpson(|x| x * x * x, 0.0, 1.0, 10).unwrap();
/// assert!((result - 0.25).abs() < 1e-12);
/// ```
pub fn simpson<F>(function: F, a: f64, b: f64, intervals: usize) -> Result<f64, QuadratureError>
where
    F: FnMut(f64) -> f64,
{
    let mut function = function;
    try_simpson(
        |x| Ok::<f64, std::convert::Infallible>(function(x)),
        a,
        b,
        intervals,
    )
}

/// Fallible variant of [`simpson`].
pub fn try_simpson<F, E>(
    mut function: F,
    a: f64,
    b: f64,
    intervals: usize,
) -> Result<f64, QuadratureError>
where
    F: FnMut(f64) -> Result<f64, E>,
    E: Display,
{
    validate_interval(a, b)?;
    if intervals == 0 {
        return Err(QuadratureError::InvalidOptions(
            "intervals must be at least 1".to_owned(),
        ));
    }
    if (a - b).abs() < f64::EPSILON {
        return Ok(0.0);
    }

    // Simpson's 1/3 requires an even number of subintervals
    let n = if intervals.is_multiple_of(2) {
        intervals
    } else {
        intervals + 1
    };
    let h = (b - a) / n as f64;

    let mut sum = eval_finite(&mut function, a)? + eval_finite(&mut function, b)?;

    for i in 1..n {
        let x = a + i as f64 * h;
        let weight = if i % 2 == 1 { 4.0 } else { 2.0 };
        sum += weight * eval_finite(&mut function, x)?;
    }

    Ok(sum * (h / 3.0))
}

// -----------------------------------------------------------------------------
// Gauss-Legendre Quadrature
// -----------------------------------------------------------------------------

/// Supported Gauss-Legendre orders.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GaussLegendreOrder {
    /// 3-point rule (exact for polynomials up to degree 5).
    Three = 3,
    /// 5-point rule (exact for polynomials up to degree 9).
    Five = 5,
    /// 7-point rule (exact for polynomials up to degree 13).
    Seven = 7,
    /// 10-point rule (exact for polynomials up to degree 19).
    Ten = 10,
    /// 16-point rule (exact for polynomials up to degree 31).
    Sixteen = 16,
}

impl TryFrom<usize> for GaussLegendreOrder {
    type Error = QuadratureError;

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        match value {
            3 => Ok(Self::Three),
            5 => Ok(Self::Five),
            7 => Ok(Self::Seven),
            10 => Ok(Self::Ten),
            16 => Ok(Self::Sixteen),
            other => Err(QuadratureError::InvalidOptions(format!(
                "unsupported Gauss-Legendre order {other}; supported orders are 3, 5, 7, 10, 16"
            ))),
        }
    }
}

/// Approximates the definite integral using Gauss-Legendre quadrature.
///
/// # Examples
///
/// ```
/// use graphcalc_numerics::{gauss_legendre, GaussLegendreOrder};
///
/// // Integrates x^4 exactly with 3 or more points
/// let result = gauss_legendre(|x| x.powi(4), 0.0, 1.0, GaussLegendreOrder::Five).unwrap();
/// assert!((result - 0.2).abs() < 1e-12);
/// ```
pub fn gauss_legendre<F>(
    function: F,
    a: f64,
    b: f64,
    order: GaussLegendreOrder,
) -> Result<f64, QuadratureError>
where
    F: FnMut(f64) -> f64,
{
    let mut function = function;
    try_gauss_legendre(
        |x| Ok::<f64, std::convert::Infallible>(function(x)),
        a,
        b,
        order,
    )
}

/// Fallible variant of [`gauss_legendre`].
pub fn try_gauss_legendre<F, E>(
    mut function: F,
    a: f64,
    b: f64,
    order: GaussLegendreOrder,
) -> Result<f64, QuadratureError>
where
    F: FnMut(f64) -> Result<f64, E>,
    E: Display,
{
    validate_interval(a, b)?;
    if (a - b).abs() < f64::EPSILON {
        return Ok(0.0);
    }

    let nodes_and_weights: &'static [(f64, f64)] = match order {
        GaussLegendreOrder::Three => &GL_3,
        GaussLegendreOrder::Five => &GL_5,
        GaussLegendreOrder::Seven => &GL_7,
        GaussLegendreOrder::Ten => &GL_10,
        GaussLegendreOrder::Sixteen => &GL_16,
    };

    let mid = 0.5 * (a + b);
    let half_width = 0.5 * (b - a);

    let mut sum = 0.0;
    for &(xi, wi) in nodes_and_weights {
        let x = mid + half_width * xi;
        let fx = eval_finite(&mut function, x)?;
        sum += wi * fx;
    }

    Ok(sum * half_width)
}

// -----------------------------------------------------------------------------
// Adaptive Simpson's Quadrature
// -----------------------------------------------------------------------------

/// Approximates the definite integral using adaptive Simpson's quadrature with
/// Richardson extrapolation.
///
/// Automatically subdivides intervals until the estimated error satisfies:
/// `error <= abs_tolerance + rel_tolerance * |integral|`.
///
/// # Examples
///
/// ```
/// use graphcalc_numerics::{adaptive_simpson, QuadratureOptions};
///
/// // Integrates Gaussian function e^(-x^2) over [0, 1]
/// let result = adaptive_simpson(
///     |x| (-x * x).exp(),
///     0.0,
///     1.0,
///     QuadratureOptions::default(),
/// )
/// .unwrap();
///
/// // Known analytical value is sqrt(pi)/2 * erf(1) ≈ 0.746824132812427
/// assert!((result.value - 0.746_824_132_812_427).abs() < 1e-8);
/// assert!(result.evaluations > 3);
/// ```
pub fn adaptive_simpson<F>(
    function: F,
    a: f64,
    b: f64,
    options: QuadratureOptions,
) -> Result<QuadratureResult, QuadratureError>
where
    F: FnMut(f64) -> f64,
{
    let mut function = function;
    try_adaptive_simpson(
        |x| Ok::<f64, std::convert::Infallible>(function(x)),
        a,
        b,
        options,
    )
}

/// Fallible variant of [`adaptive_simpson`].
pub fn try_adaptive_simpson<F, E>(
    mut function: F,
    a: f64,
    b: f64,
    options: QuadratureOptions,
) -> Result<QuadratureResult, QuadratureError>
where
    F: FnMut(f64) -> Result<f64, E>,
    E: Display,
{
    validate_interval(a, b)?;
    options.validate()?;

    if (a - b).abs() < f64::EPSILON {
        return Ok(QuadratureResult {
            value: 0.0,
            estimated_error: 0.0,
            evaluations: 0,
            subdivisions: 0,
        });
    }

    // Support reverse intervals [b, a] gracefully
    let (left, right, sign) = if a < b { (a, b, 1.0) } else { (b, a, -1.0) };

    let fa = eval_finite(&mut function, left)?;
    let fb = eval_finite(&mut function, right)?;
    let mid = 0.5 * (left + right);
    let fm = eval_finite(&mut function, mid)?;

    let mut state = AdaptiveState {
        function: &mut function,
        evaluations: 3,
        subdivisions: 0,
        options,
    };

    let initial_simpson = (right - left) * (fa + 4.0 * fm + fb) / 6.0;
    let initial_tol = options.abs_tolerance + options.rel_tolerance * initial_simpson.abs();

    let (val, err) = state.recurse(left, right, fa, fm, fb, initial_simpson, initial_tol, 0)?;

    Ok(QuadratureResult {
        value: sign * val,
        estimated_error: err,
        evaluations: state.evaluations,
        subdivisions: state.subdivisions,
    })
}

struct AdaptiveState<'a, F> {
    function: &'a mut F,
    evaluations: usize,
    subdivisions: usize,
    options: QuadratureOptions,
}

impl<F, E> AdaptiveState<'_, F>
where
    F: FnMut(f64) -> Result<f64, E>,
    E: Display,
{
    #[allow(clippy::too_many_arguments)]
    fn recurse(
        &mut self,
        a: f64,
        b: f64,
        fa: f64,
        fm: f64,
        fb: f64,
        whole_simpson: f64,
        tolerance: f64,
        depth: usize,
    ) -> Result<(f64, f64), QuadratureError> {
        if self.evaluations >= self.options.max_evaluations {
            return Err(QuadratureError::MaxEvaluationsExceeded {
                evaluations: self.evaluations,
                partial_value: whole_simpson,
                estimated_error: tolerance,
            });
        }

        let mid = 0.5 * (a + b);
        let left_mid = 0.5 * (a + mid);
        let right_mid = 0.5 * (mid + b);

        let flm = eval_finite(self.function, left_mid)?;
        let frm = eval_finite(self.function, right_mid)?;
        self.evaluations += 2;
        self.subdivisions += 1;

        let left_simpson = (mid - a) * (fa + 4.0 * flm + fm) / 6.0;
        let right_simpson = (b - mid) * (fm + 4.0 * frm + fb) / 6.0;
        let subdivided_simpson = left_simpson + right_simpson;

        let delta = subdivided_simpson - whole_simpson;
        let error_estimate = delta.abs() / 15.0;

        if error_estimate <= tolerance || depth >= self.options.max_depth {
            // Richardson extrapolation gives O(h^6) accuracy for Simpson's rule
            let extrapolated = subdivided_simpson + delta / 15.0;
            return Ok((extrapolated, error_estimate));
        }

        let half_tol = 0.5 * tolerance;
        let (left_val, left_err) =
            self.recurse(a, mid, fa, flm, fm, left_simpson, half_tol, depth + 1)?;
        let (right_val, right_err) =
            self.recurse(mid, b, fm, frm, fb, right_simpson, half_tol, depth + 1)?;

        Ok((left_val + right_val, left_err + right_err))
    }
}

// -----------------------------------------------------------------------------
// Romberg Quadrature
// -----------------------------------------------------------------------------

/// Approximates the definite integral using Romberg's method with Richardson extrapolation.
///
/// Romberg integration combines successive step halving on the trapezoidal rule with
/// polynomial Richardson extrapolation to achieve high-order accuracy.
///
/// # Examples
///
/// ```
/// use graphcalc_numerics::{QuadratureOptions, romberg};
///
/// let result = romberg(|x| x.exp(), 0.0, 1.0, QuadratureOptions::default()).unwrap();
/// assert!((result.value - (std::f64::consts::E - 1.0)).abs() < 1e-9);
/// ```
pub fn romberg<F>(
    function: F,
    a: f64,
    b: f64,
    options: QuadratureOptions,
) -> Result<QuadratureResult, QuadratureError>
where
    F: FnMut(f64) -> f64,
{
    let mut function = function;
    try_romberg(
        |x| Ok::<f64, std::convert::Infallible>(function(x)),
        a,
        b,
        options,
    )
}

/// Fallible variant of [`romberg`].
pub fn try_romberg<F, E>(
    mut function: F,
    a: f64,
    b: f64,
    options: QuadratureOptions,
) -> Result<QuadratureResult, QuadratureError>
where
    F: FnMut(f64) -> Result<f64, E>,
    E: Display,
{
    validate_interval(a, b)?;
    options.validate()?;

    if (a - b).abs() < f64::EPSILON {
        return Ok(QuadratureResult {
            value: 0.0,
            estimated_error: 0.0,
            evaluations: 0,
            subdivisions: 0,
        });
    }

    let (left, right, sign) = if a < b { (a, b, 1.0) } else { (b, a, -1.0) };
    let max_k = options.max_depth.clamp(2, 16);

    let mut r = vec![vec![0.0; max_k + 1]; max_k + 1];
    let mut evaluations = 2;

    let fa = eval_finite(&mut function, left)?;
    let fb = eval_finite(&mut function, right)?;
    r[0][0] = 0.5 * (right - left) * (fa + fb);

    let mut last_error = f64::INFINITY;

    for k in 1..=max_k {
        let n_steps = 1usize << (k - 1);
        let h = (right - left) / (1usize << k) as f64;

        let mut midpoint_sum = 0.0;
        for i in 1..=n_steps {
            let x = left + (2 * i - 1) as f64 * h;
            midpoint_sum += eval_finite(&mut function, x)?;
            evaluations += 1;
        }

        r[k][0] = 0.5 * r[k - 1][0] + h * midpoint_sum;

        let mut four_j = 1.0;
        for j in 1..=k {
            four_j *= 4.0;
            r[k][j] = (four_j * r[k][j - 1] - r[k - 1][j - 1]) / (four_j - 1.0);
        }

        let current_val = r[k][k];
        let error_estimate = (current_val - r[k - 1][k - 1]).abs();
        last_error = error_estimate;

        let tol = options.abs_tolerance + options.rel_tolerance * current_val.abs();
        if error_estimate <= tol && k >= 2 {
            return Ok(QuadratureResult {
                value: sign * current_val,
                estimated_error: error_estimate,
                evaluations,
                subdivisions: k,
            });
        }
    }

    Ok(QuadratureResult {
        value: sign * r[max_k][max_k],
        estimated_error: last_error,
        evaluations,
        subdivisions: max_k,
    })
}

// -----------------------------------------------------------------------------
// Helpers & Validation
// -----------------------------------------------------------------------------

fn validate_interval(a: f64, b: f64) -> Result<(), QuadratureError> {
    if !a.is_finite() {
        return Err(QuadratureError::InvalidInterval {
            start: a,
            end: b,
            reason: "interval start must be finite".to_owned(),
        });
    }
    if !b.is_finite() {
        return Err(QuadratureError::InvalidInterval {
            start: a,
            end: b,
            reason: "interval end must be finite".to_owned(),
        });
    }
    Ok(())
}

fn eval_finite<F, E>(function: &mut F, x: f64) -> Result<f64, QuadratureError>
where
    F: FnMut(f64) -> Result<f64, E>,
    E: Display,
{
    match function(x) {
        Ok(val) => {
            if val.is_finite() {
                Ok(val)
            } else {
                Err(QuadratureError::NonFiniteValue { x, value: val })
            }
        }
        Err(err) => Err(QuadratureError::EvaluationFailed {
            x,
            message: err.to_string(),
        }),
    }
}

// -----------------------------------------------------------------------------
// Precomputed Gauss-Legendre Abscissae and Weights on [-1, 1]
// -----------------------------------------------------------------------------

static GL_3: [(f64, f64); 3] = [
    (-0.774_596_669_241_483_4, 5.0 / 9.0),
    (0.0, 8.0 / 9.0),
    (0.774_596_669_241_483_4, 5.0 / 9.0),
];

static GL_5: [(f64, f64); 5] = [
    (-0.906_179_845_938_664, 0.236_926_885_056_189_08),
    (-0.538_469_310_105_683_1, 0.478_628_670_499_366_47),
    (0.0, 0.568_888_888_888_888_9),
    (0.538_469_310_105_683_1, 0.478_628_670_499_366_47),
    (0.906_179_845_938_664, 0.236_926_885_056_189_08),
];

static GL_7: [(f64, f64); 7] = [
    (-0.949_107_912_342_758_5, 0.129_484_966_168_869_7),
    (-0.741_531_185_599_394_4, 0.279_705_391_489_276_67),
    (-0.405_845_151_377_397_2, 0.381_830_050_505_118_9),
    (0.0, 0.417_959_183_673_469_4),
    (0.405_845_151_377_397_2, 0.381_830_050_505_118_9),
    (0.741_531_185_599_394_4, 0.279_705_391_489_276_67),
    (0.949_107_912_342_758_5, 0.129_484_966_168_869_7),
];

static GL_10: [(f64, f64); 10] = [
    (-0.973_906_528_517_171_7, 0.066_671_344_308_688_14),
    (-0.865_063_366_688_984_5, 0.149_451_349_150_580_6),
    (-0.679_409_568_299_024_4, 0.219_086_362_515_982_04),
    (-0.433_395_394_129_247_2, 0.269_266_719_309_996_35),
    (-0.148_874_338_981_631_2, 0.295_524_224_714_752_87),
    (0.148_874_338_981_631_2, 0.295_524_224_714_752_87),
    (0.433_395_394_129_247_2, 0.269_266_719_309_996_35),
    (0.679_409_568_299_024_4, 0.219_086_362_515_982_04),
    (0.865_063_366_688_984_5, 0.149_451_349_150_580_6),
    (0.973_906_528_517_171_7, 0.066_671_344_308_688_14),
];

static GL_16: [(f64, f64); 16] = [
    (-0.989_400_934_991_649_9, 0.027_152_459_411_754_095),
    (-0.944_575_023_073_232_6, 0.062_253_523_938_647_89),
    (-0.865_631_202_387_831_8, 0.095_158_511_682_492_78),
    (-0.755_404_408_355_003, 0.124_628_971_255_533_87),
    (-0.617_876_244_402_643_8, 0.149_595_988_816_576_73),
    (-0.458_016_777_657_227_37, 0.169_156_519_395_002_54),
    (-0.281_603_550_779_258_9, 0.182_603_415_044_923_59),
    (-0.095_012_509_837_637_44, 0.189_450_610_455_068_5),
    (0.095_012_509_837_637_44, 0.189_450_610_455_068_5),
    (0.281_603_550_779_258_9, 0.182_603_415_044_923_59),
    (0.458_016_777_657_227_37, 0.169_156_519_395_002_54),
    (0.617_876_244_402_643_8, 0.149_595_988_816_576_73),
    (0.755_404_408_355_003, 0.124_628_971_255_533_87),
    (0.865_631_202_387_831_8, 0.095_158_511_682_492_78),
    (0.944_575_023_073_232_6, 0.062_253_523_938_647_89),
    (0.989_400_934_991_649_9, 0.027_152_459_411_754_095),
];

// -----------------------------------------------------------------------------
// Unit Tests
// -----------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integrates_polynomials_exactly_with_simpson() {
        // \int_0^2 (3x^2 - 2x + 1) dx = [x^3 - x^2 + x]_0^2 = 8 - 4 + 2 = 6
        let result = simpson(|x| 3.0 * x * x - 2.0 * x + 1.0, 0.0, 2.0, 4).unwrap();
        assert!((result - 6.0).abs() < 1e-12);
    }

    #[test]
    fn integrates_polynomials_with_gauss_legendre() {
        // Order 5 is exact for polynomials up to degree 9
        // \int_0^1 x^7 dx = 1/8 = 0.125
        let result = gauss_legendre(|x| x.powi(7), 0.0, 1.0, GaussLegendreOrder::Five).unwrap();
        assert!((result - 0.125).abs() < 1e-12);

        // Order 16 on a trigonometric polynomial
        // \int_0^pi sin(x) dx = 2
        let trig = gauss_legendre(
            f64::sin,
            0.0,
            std::f64::consts::PI,
            GaussLegendreOrder::Sixteen,
        )
        .unwrap();
        assert!((trig - 2.0).abs() < 1e-12);
    }

    #[test]
    fn adaptive_simpson_gaussian_integral() {
        // \int_0^1 e^(-x^2) dx ≈ 0.746824132812427
        let options = QuadratureOptions {
            abs_tolerance: 1e-12,
            rel_tolerance: 1e-11,
            ..QuadratureOptions::default()
        };
        let result = adaptive_simpson(|x| (-x * x).exp(), 0.0, 1.0, options).unwrap();

        assert!((result.value - 0.746_824_132_812_427).abs() < 1e-10);
        assert!(result.estimated_error <= 1e-10);
        assert!(result.evaluations > 3);
    }

    #[test]
    fn adaptive_simpson_rational_arctan() {
        // \int_0^1 4/(1 + x^2) dx = 4 * pi/4 = pi
        let options = QuadratureOptions {
            abs_tolerance: 1e-12,
            rel_tolerance: 1e-11,
            ..QuadratureOptions::default()
        };
        let result = adaptive_simpson(|x| 4.0 / (1.0 + x * x), 0.0, 1.0, options).unwrap();

        assert!((result.value - std::f64::consts::PI).abs() < 1e-10);
    }

    #[test]
    fn supports_reversed_interval() {
        let forward = adaptive_simpson(|x| x * x, 0.0, 2.0, QuadratureOptions::default()).unwrap();
        let backward = adaptive_simpson(|x| x * x, 2.0, 0.0, QuadratureOptions::default()).unwrap();

        assert!((forward.value - 8.0 / 3.0).abs() < 1e-10);
        assert!((backward.value + 8.0 / 3.0).abs() < 1e-10);
        assert!((forward.value + backward.value).abs() < 1e-12);
    }

    #[test]
    fn identical_endpoints_returns_zero() {
        let result = adaptive_simpson(|x| x * x, 2.5, 2.5, QuadratureOptions::default()).unwrap();
        assert_eq!(result.value, 0.0);
        assert_eq!(result.evaluations, 0);
    }

    #[test]
    fn detects_non_finite_evaluations() {
        // 1/x at x = 0 is non-finite
        let err =
            adaptive_simpson(|x| 1.0 / x, 0.0, 1.0, QuadratureOptions::default()).unwrap_err();
        assert!(matches!(err, QuadratureError::NonFiniteValue { .. }));
    }

    #[test]
    fn detects_invalid_intervals() {
        let err = adaptive_simpson(|x| x, f64::NAN, 1.0, QuadratureOptions::default()).unwrap_err();
        assert!(matches!(err, QuadratureError::InvalidInterval { .. }));
    }

    #[test]
    fn propagates_evaluation_errors() {
        let err = try_adaptive_simpson(
            |x| {
                if x > 0.5 {
                    Err("sample domain error")
                } else {
                    Ok(x)
                }
            },
            0.0,
            1.0,
            QuadratureOptions::default(),
        )
        .unwrap_err();

        assert!(matches!(err, QuadratureError::EvaluationFailed { .. }));
    }

    #[test]
    fn composite_trapezoid_convergence() {
        // \int_0^1 x dx = 0.5
        let result = trapezoid(|x| x, 0.0, 1.0, 10).unwrap();
        assert!((result - 0.5).abs() < 1e-12);
    }

    #[test]
    fn romberg_exponential_convergence() {
        // \int_0^1 e^x dx = e - 1
        let result = romberg(|x| x.exp(), 0.0, 1.0, QuadratureOptions::default()).unwrap();
        assert!((result.value - (std::f64::consts::E - 1.0)).abs() < 1e-10);
    }
}
