//! Graph-oriented numerical utilities.
//!
//! This crate samples expression trees through the evaluator and returns plain
//! data. It does not depend on egui or any renderer.

use graphcalc_ast::Expr;
use graphcalc_evaluator::{EvalContext, EvalError};
pub use graphcalc_numerics::{QuadratureOptions, QuadratureResult};
use graphcalc_numerics::{
    RootFindingOptions, bisection, try_adaptive_simpson, try_simpson, try_trapezoid,
};

const DEFAULT_SAMPLES: usize = 1200;
const ROOT_SCAN_SAMPLES: usize = 768;
const ROOT_BISECTION_STEPS: usize = 64;
const FEATURE_SCAN_SAMPLES: usize = 768;
const EXTREMUM_BISECTION_STEPS: usize = 48;

/// Rectangular graph viewport.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GraphViewport {
    /// Minimum visible x value.
    pub x_min: f64,
    /// Maximum visible x value.
    pub x_max: f64,
    /// Minimum visible y value.
    pub y_min: f64,
    /// Maximum visible y value.
    pub y_max: f64,
    /// Number of horizontal samples.
    pub samples: usize,
}

impl Default for GraphViewport {
    fn default() -> Self {
        Self {
            x_min: -10.0,
            x_max: 10.0,
            y_min: -10.0,
            y_max: 10.0,
            samples: DEFAULT_SAMPLES,
        }
    }
}

impl GraphViewport {
    /// Creates a viewport with validated sample count.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_graph::GraphViewport;
    ///
    /// let viewport = GraphViewport::new(-1.0, 1.0, -2.0, 2.0, 0);
    /// assert!(viewport.samples >= 2);
    /// ```
    #[must_use]
    pub fn new(x_min: f64, x_max: f64, y_min: f64, y_max: f64, samples: usize) -> Self {
        Self {
            x_min,
            x_max,
            y_min,
            y_max,
            samples: samples.max(2),
        }
        .normalized()
    }

    /// Returns a viewport with ordered bounds and a minimum sample count.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_graph::GraphViewport;
    ///
    /// let viewport = GraphViewport::new(5.0, -5.0, 1.0, -1.0, 20);
    /// assert_eq!((viewport.x_min, viewport.x_max), (-5.0, 5.0));
    /// ```
    #[must_use]
    pub fn normalized(mut self) -> Self {
        if self.x_min > self.x_max {
            std::mem::swap(&mut self.x_min, &mut self.x_max);
        }
        if self.y_min > self.y_max {
            std::mem::swap(&mut self.y_min, &mut self.y_max);
        }
        if (self.x_max - self.x_min).abs() < f64::EPSILON {
            self.x_min -= 1.0;
            self.x_max += 1.0;
        }
        if (self.y_max - self.y_min).abs() < f64::EPSILON {
            self.y_min -= 1.0;
            self.y_max += 1.0;
        }
        self.samples = self.samples.max(2);
        self
    }
}

/// A sampled graph broken into continuous polyline segments.
#[derive(Debug, Clone, PartialEq)]
pub struct GraphSeries {
    /// Continuous `[x, y]` line segments.
    pub segments: Vec<Vec<[f64; 2]>>,
    /// Number of points skipped because evaluation failed or looked discontinuous.
    pub skipped_points: usize,
}

impl GraphSeries {
    /// Returns true if no drawable segment contains at least two points.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_graph::GraphSeries;
    ///
    /// let series = GraphSeries { segments: Vec::new(), skipped_points: 0 };
    /// assert!(series.is_empty());
    /// ```
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.segments.iter().all(|segment| segment.len() < 2)
    }
}

/// Approximate x-axis root.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RootEstimate {
    /// Root x coordinate.
    pub x: f64,
    /// Residual y value at the estimate.
    pub y: f64,
}

/// Approximate intersection between two Cartesian graphs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IntersectionEstimate {
    /// Intersection x coordinate.
    pub x: f64,
    /// Intersection y coordinate.
    pub y: f64,
    /// Residual difference between both graphs at the estimate.
    pub residual: f64,
}

/// Local extremum classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtremumKind {
    /// Local minimum.
    Minimum,
    /// Local maximum.
    Maximum,
}

/// Approximate local extremum.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExtremumEstimate {
    /// Extremum kind.
    pub kind: ExtremumKind,
    /// Extremum x coordinate.
    pub x: f64,
    /// Extremum y coordinate.
    pub y: f64,
}

/// Y-axis intercept.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct YIntercept {
    /// Intercept y coordinate at `x = 0`.
    pub y: f64,
}

/// Samples `expr` as a Cartesian function of `variable`.
///
/// # Examples
///
/// ```
/// use graphcalc_ast::Expr;
/// use graphcalc_evaluator::EvalContext;
/// use graphcalc_graph::{GraphViewport, sample_cartesian};
///
/// let series = sample_cartesian(
///     &Expr::Variable("x".to_owned()),
///     &EvalContext::new(),
///     &GraphViewport::default(),
///     "x",
/// );
/// assert!(!series.is_empty());
/// ```
#[must_use]
pub fn sample_cartesian(
    expr: &Expr,
    context: &EvalContext,
    viewport: &GraphViewport,
    variable: &str,
) -> GraphSeries {
    let viewport = viewport.normalized();
    sample_values(&viewport, |x| evaluate_at(expr, context, variable, x))
}

/// Estimates the derivative of `expr` at `x` using a central difference.
///
/// # Errors
///
/// Returns an evaluator error if either nearby point cannot be evaluated.
///
/// # Examples
///
/// ```
/// use graphcalc_ast::{BinaryOp, Expr};
/// use graphcalc_evaluator::EvalContext;
/// use graphcalc_graph::derivative_at;
/// use graphcalc_numerics::NumericLiteral;
///
/// let expr = Expr::Binary {
///     op: BinaryOp::Pow,
///     lhs: Expr::Variable("x".to_owned()).boxed(),
///     rhs: Expr::Number(NumericLiteral::parse("2").unwrap()).boxed(),
/// };
/// let slope = derivative_at(&expr, &EvalContext::new(), "x", 3.0, 1e-5).unwrap();
/// assert!((slope - 6.0).abs() < 1e-4);
/// ```
pub fn derivative_at(
    expr: &Expr,
    context: &EvalContext,
    variable: &str,
    x: f64,
    step: f64,
) -> Result<f64, EvalError> {
    let h = step.abs().max(1e-8);
    let left = evaluate_at_result(expr, context, variable, x - h)?;
    let right = evaluate_at_result(expr, context, variable, x + h)?;
    Ok((right - left) / (2.0 * h))
}

/// Samples a numerical derivative curve for `expr`.
///
/// # Examples
///
/// ```
/// use graphcalc_ast::Expr;
/// use graphcalc_evaluator::EvalContext;
/// use graphcalc_graph::{GraphViewport, sample_derivative};
///
/// let series = sample_derivative(
///     &Expr::Variable("x".to_owned()),
///     &EvalContext::new(),
///     &GraphViewport::default(),
///     "x",
/// );
/// assert!(!series.is_empty());
/// ```
#[must_use]
pub fn sample_derivative(
    expr: &Expr,
    context: &EvalContext,
    viewport: &GraphViewport,
    variable: &str,
) -> GraphSeries {
    let viewport = viewport.normalized();
    let step = ((viewport.x_max - viewport.x_min) / viewport.samples as f64)
        .abs()
        .max(1e-5);
    sample_values(&viewport, |x| {
        derivative_at(expr, context, variable, x, step).ok()
    })
}

/// Approximates a definite integral using the trapezoid rule.
///
/// # Errors
///
/// Returns an evaluator error if a sampled point cannot be evaluated.
///
/// # Examples
///
/// ```
/// use graphcalc_ast::Expr;
/// use graphcalc_evaluator::EvalContext;
/// use graphcalc_graph::integrate_trapezoid;
///
/// let value = integrate_trapezoid(
///     &Expr::Variable("x".to_owned()),
///     &EvalContext::new(),
///     "x",
///     0.0,
///     1.0,
///     100,
/// ).unwrap();
/// assert!((value - 0.5).abs() < 1e-12);
/// ```
pub fn integrate_trapezoid(
    expr: &Expr,
    context: &EvalContext,
    variable: &str,
    start: f64,
    end: f64,
    slices: usize,
) -> Result<f64, EvalError> {
    let mut eval_error = None;
    let result = try_trapezoid(
        |x| match evaluate_at_result(expr, context, variable, x) {
            Ok(v) => Ok(v),
            Err(err) => {
                eval_error = Some(err);
                Err("eval error")
            }
        },
        start,
        end,
        slices,
    );
    if let Some(err) = eval_error {
        return Err(err);
    }
    result.map_err(|err| EvalError::UnknownVariable(err.to_string()))
}

/// Approximates a definite integral using composite Simpson's 1/3 rule.
///
/// # Errors
///
/// Returns an evaluator error if a sampled point cannot be evaluated.
///
/// # Examples
///
/// ```
/// use graphcalc_ast::Expr;
/// use graphcalc_evaluator::EvalContext;
/// use graphcalc_graph::integrate_simpson;
///
/// let value = integrate_simpson(
///     &Expr::Variable("x".to_owned()),
///     &EvalContext::new(),
///     "x",
///     0.0,
///     1.0,
///     10,
/// ).unwrap();
/// assert!((value - 0.5).abs() < 1e-12);
/// ```
pub fn integrate_simpson(
    expr: &Expr,
    context: &EvalContext,
    variable: &str,
    start: f64,
    end: f64,
    slices: usize,
) -> Result<f64, EvalError> {
    let mut eval_error = None;
    let result = try_simpson(
        |x| match evaluate_at_result(expr, context, variable, x) {
            Ok(v) => Ok(v),
            Err(err) => {
                eval_error = Some(err);
                Err("eval error")
            }
        },
        start,
        end,
        slices,
    );
    if let Some(err) = eval_error {
        return Err(err);
    }
    result.map_err(|err| EvalError::UnknownVariable(err.to_string()))
}

/// Approximates a definite integral using adaptive Simpson's quadrature.
///
/// # Errors
///
/// Returns an evaluator error if evaluation fails or quadrature exceeds budget.
///
/// # Examples
///
/// ```
/// use graphcalc_ast::Expr;
/// use graphcalc_evaluator::EvalContext;
/// use graphcalc_graph::{integrate_adaptive, QuadratureOptions};
///
/// let result = integrate_adaptive(
///     &Expr::Variable("x".to_owned()),
///     &EvalContext::new(),
///     "x",
///     0.0,
///     1.0,
///     QuadratureOptions::default(),
/// ).unwrap();
/// assert!((result.value - 0.5).abs() < 1e-8);
/// ```
pub fn integrate_adaptive(
    expr: &Expr,
    context: &EvalContext,
    variable: &str,
    start: f64,
    end: f64,
    options: QuadratureOptions,
) -> Result<QuadratureResult, EvalError> {
    let mut eval_error = None;
    let result = try_adaptive_simpson(
        |x| match evaluate_at_result(expr, context, variable, x) {
            Ok(v) => Ok(v),
            Err(err) => {
                eval_error = Some(err);
                Err("eval error")
            }
        },
        start,
        end,
        options,
    );
    if let Some(err) = eval_error {
        return Err(err);
    }
    result.map_err(|err| EvalError::UnknownVariable(err.to_string()))
}

/// Finds approximate roots in the viewport using sign-change scanning and bisection.
///
/// # Examples
///
/// ```
/// use graphcalc_ast::Expr;
/// use graphcalc_evaluator::EvalContext;
/// use graphcalc_graph::{find_roots, GraphViewport};
///
/// let roots = find_roots(
///     &Expr::Variable("x".to_owned()),
///     &EvalContext::new(),
///     &GraphViewport::default(),
///     "x",
/// );
/// assert!(roots.iter().any(|root| root.x.abs() < 1e-8));
/// ```
#[must_use]
pub fn find_roots(
    expr: &Expr,
    context: &EvalContext,
    viewport: &GraphViewport,
    variable: &str,
) -> Vec<RootEstimate> {
    let viewport = viewport.normalized();
    let samples = ROOT_SCAN_SAMPLES.max(2);
    let step = (viewport.x_max - viewport.x_min) / (samples - 1) as f64;
    let mut roots = Vec::new();
    let mut previous: Option<(f64, f64)> = None;

    for index in 0..samples {
        let x = viewport.x_min + index as f64 * step;
        let y = evaluate_at(expr, context, variable, x);
        let Some(y) = y else {
            previous = None;
            continue;
        };

        if y.abs() <= 1e-9 {
            push_root(&mut roots, RootEstimate { x, y });
        }

        if let Some((prev_x, prev_y)) = previous
            && prev_y.signum() != y.signum()
            && let Some(root) = bisect_root(expr, context, variable, prev_x, x)
        {
            push_root(&mut roots, root);
        }

        previous = Some((x, y));
    }

    roots
}

/// Finds the y-axis intercept when `x = 0` can be evaluated.
///
/// # Examples
///
/// ```
/// use graphcalc_evaluator::EvalContext;
/// use graphcalc_graph::find_y_intercept;
/// use graphcalc_parser::parse_expression;
///
/// let expr = parse_expression("x + 2").unwrap();
/// assert_eq!(find_y_intercept(&expr, &EvalContext::new(), "x").unwrap().y, 2.0);
/// ```
#[must_use]
pub fn find_y_intercept(expr: &Expr, context: &EvalContext, variable: &str) -> Option<YIntercept> {
    evaluate_at(expr, context, variable, 0.0).map(|y| YIntercept { y })
}

/// Finds approximate intersections between two Cartesian functions.
///
/// # Examples
///
/// ```
/// use graphcalc_evaluator::EvalContext;
/// use graphcalc_graph::{find_intersections, GraphViewport};
/// use graphcalc_parser::parse_expression;
///
/// let lhs = parse_expression("x").unwrap();
/// let rhs = parse_expression("2 - x").unwrap();
/// let points = find_intersections(&lhs, &rhs, &EvalContext::new(), &GraphViewport::default(), "x");
/// assert!(points.iter().any(|point| (point.x - 1.0).abs() < 1e-6));
/// ```
#[must_use]
pub fn find_intersections(
    lhs: &Expr,
    rhs: &Expr,
    context: &EvalContext,
    viewport: &GraphViewport,
    variable: &str,
) -> Vec<IntersectionEstimate> {
    let viewport = viewport.normalized();
    let samples = FEATURE_SCAN_SAMPLES.max(2);
    let step = (viewport.x_max - viewport.x_min) / (samples - 1) as f64;
    let mut intersections = Vec::new();
    let mut previous: Option<(f64, f64)> = None;

    for index in 0..samples {
        let x = viewport.x_min + index as f64 * step;
        let Some(delta) = graph_delta(lhs, rhs, context, variable, x) else {
            previous = None;
            continue;
        };

        if delta.abs() <= 1e-9
            && let Some(point) = intersection_at(lhs, rhs, context, variable, x)
        {
            push_intersection(&mut intersections, point);
        }

        if let Some((prev_x, prev_delta)) = previous
            && prev_delta.signum() != delta.signum()
            && let Some(point) = bisect_intersection(lhs, rhs, context, variable, prev_x, x)
        {
            push_intersection(&mut intersections, point);
        }

        previous = Some((x, delta));
    }

    intersections
}

/// Finds approximate local extrema in the viewport by scanning derivative sign changes.
///
/// # Examples
///
/// ```
/// use graphcalc_evaluator::EvalContext;
/// use graphcalc_graph::{find_extrema, ExtremumKind, GraphViewport};
/// use graphcalc_parser::parse_expression;
///
/// let expr = parse_expression("x^2").unwrap();
/// let extrema = find_extrema(&expr, &EvalContext::new(), &GraphViewport::default(), "x");
/// assert!(extrema.iter().any(|point| point.kind == ExtremumKind::Minimum && point.x.abs() < 1e-5));
/// ```
#[must_use]
pub fn find_extrema(
    expr: &Expr,
    context: &EvalContext,
    viewport: &GraphViewport,
    variable: &str,
) -> Vec<ExtremumEstimate> {
    let viewport = viewport.normalized();
    let samples = FEATURE_SCAN_SAMPLES.max(3);
    let step = (viewport.x_max - viewport.x_min) / (samples - 1) as f64;
    let derivative_step = step.abs().max(1e-5);
    let mut extrema = Vec::new();
    let mut previous: Option<(f64, f64)> = None;

    for index in 0..samples {
        let x = viewport.x_min + index as f64 * step;
        let derivative = derivative_at(expr, context, variable, x, derivative_step).ok();
        let Some(derivative) = derivative.filter(|&value| value.is_finite()) else {
            previous = None;
            continue;
        };

        if let Some((prev_x, prev_derivative)) = previous
            && prev_derivative.signum() != derivative.signum()
            && let Some(point) = bisect_extremum(
                expr,
                context,
                variable,
                prev_x,
                x,
                derivative_step,
                prev_derivative,
                derivative,
            )
        {
            push_extremum(&mut extrema, point);
        }

        previous = Some((x, derivative));
    }

    extrema
}

fn sample_values(
    viewport: &GraphViewport,
    mut evaluate: impl FnMut(f64) -> Option<f64>,
) -> GraphSeries {
    let step = (viewport.x_max - viewport.x_min) / (viewport.samples - 1) as f64;
    let y_range = (viewport.y_max - viewport.y_min).abs().max(1.0);
    let jump_limit = y_range * 8.0;
    let y_floor = viewport.y_min - y_range * 4.0;
    let y_ceiling = viewport.y_max + y_range * 4.0;

    let mut segments = Vec::new();
    let mut current = Vec::new();
    let mut skipped_points = 0usize;
    let mut previous_y: Option<f64> = None;

    for index in 0..viewport.samples {
        let x = viewport.x_min + index as f64 * step;
        let Some(y) = evaluate(x) else {
            skipped_points += 1;
            finish_segment(&mut segments, &mut current);
            previous_y = None;
            continue;
        };

        let discontinuous = previous_y.is_some_and(|previous| (y - previous).abs() > jump_limit);
        let visible_enough = (y_floor..=y_ceiling).contains(&y);
        if discontinuous || !visible_enough {
            skipped_points += 1;
            finish_segment(&mut segments, &mut current);
            previous_y = None;
            continue;
        }

        current.push([x, y]);
        previous_y = Some(y);
    }

    finish_segment(&mut segments, &mut current);
    GraphSeries {
        segments,
        skipped_points,
    }
}

fn evaluate_at(expr: &Expr, context: &EvalContext, variable: &str, x: f64) -> Option<f64> {
    evaluate_at_result(expr, context, variable, x).ok()
}

fn graph_delta(
    lhs: &Expr,
    rhs: &Expr,
    context: &EvalContext,
    variable: &str,
    x: f64,
) -> Option<f64> {
    let lhs = evaluate_at(lhs, context, variable, x)?;
    let rhs = evaluate_at(rhs, context, variable, x)?;
    let delta = lhs - rhs;
    delta.is_finite().then_some(delta)
}

fn evaluate_at_result(
    expr: &Expr,
    context: &EvalContext,
    variable: &str,
    x: f64,
) -> Result<f64, EvalError> {
    let mut local = context.clone();
    local.set_variable(variable, x)?;
    local.evaluate_numeric(expr)
}

fn finish_segment(segments: &mut Vec<Vec<[f64; 2]>>, current: &mut Vec<[f64; 2]>) {
    if current.len() >= 2 {
        segments.push(std::mem::take(current));
    } else {
        current.clear();
    }
}

fn bisect_root(
    expr: &Expr,
    context: &EvalContext,
    variable: &str,
    left_x: f64,
    right_x: f64,
) -> Option<RootEstimate> {
    let result = bisection(
        |x| evaluate_at(expr, context, variable, x).unwrap_or(f64::NAN),
        left_x,
        right_x,
        RootFindingOptions {
            max_iterations: ROOT_BISECTION_STEPS,
            residual_tolerance: 1e-12,
            ..RootFindingOptions::default()
        },
    )
    .ok()?;
    Some(RootEstimate {
        x: result.root,
        y: result.residual,
    })
}

fn bisect_intersection(
    lhs: &Expr,
    rhs: &Expr,
    context: &EvalContext,
    variable: &str,
    left_x: f64,
    right_x: f64,
) -> Option<IntersectionEstimate> {
    let result = bisection(
        |x| graph_delta(lhs, rhs, context, variable, x).unwrap_or(f64::NAN),
        left_x,
        right_x,
        RootFindingOptions {
            max_iterations: ROOT_BISECTION_STEPS,
            residual_tolerance: 1e-12,
            ..RootFindingOptions::default()
        },
    )
    .ok()?;
    intersection_at(lhs, rhs, context, variable, result.root)
}

fn intersection_at(
    lhs: &Expr,
    rhs: &Expr,
    context: &EvalContext,
    variable: &str,
    x: f64,
) -> Option<IntersectionEstimate> {
    let lhs_y = evaluate_at(lhs, context, variable, x)?;
    let rhs_y = evaluate_at(rhs, context, variable, x)?;
    let y = (lhs_y + rhs_y) * 0.5;
    let residual = (lhs_y - rhs_y).abs();
    y.is_finite()
        .then_some(IntersectionEstimate { x, y, residual })
}

#[allow(clippy::too_many_arguments)]
fn bisect_extremum(
    expr: &Expr,
    context: &EvalContext,
    variable: &str,
    mut left_x: f64,
    mut right_x: f64,
    derivative_step: f64,
    mut left_derivative: f64,
    right_derivative: f64,
) -> Option<ExtremumEstimate> {
    if left_derivative.signum() == right_derivative.signum() {
        return None;
    }

    for _ in 0..EXTREMUM_BISECTION_STEPS {
        let mid_x = (left_x + right_x) * 0.5;
        let mid_derivative = derivative_at(expr, context, variable, mid_x, derivative_step).ok()?;
        if mid_derivative.abs() <= 1e-10 {
            left_x = mid_x;
            right_x = mid_x;
            break;
        }
        if left_derivative.signum() == mid_derivative.signum() {
            left_x = mid_x;
            left_derivative = mid_derivative;
        } else {
            right_x = mid_x;
        }
    }

    let x = (left_x + right_x) * 0.5;
    let y = evaluate_at(expr, context, variable, x)?;
    let left_y = evaluate_at(expr, context, variable, x - derivative_step)?;
    let right_y = evaluate_at(expr, context, variable, x + derivative_step)?;
    let kind = if y <= left_y && y <= right_y {
        ExtremumKind::Minimum
    } else if y >= left_y && y >= right_y {
        ExtremumKind::Maximum
    } else {
        return None;
    };

    Some(ExtremumEstimate { kind, x, y })
}

fn push_root(roots: &mut Vec<RootEstimate>, root: RootEstimate) {
    if roots
        .last()
        .is_some_and(|previous| (previous.x - root.x).abs() < 1e-6)
    {
        return;
    }
    roots.push(root);
}

fn push_intersection(points: &mut Vec<IntersectionEstimate>, point: IntersectionEstimate) {
    if points
        .last()
        .is_some_and(|previous| (previous.x - point.x).abs() < 1e-6)
    {
        return;
    }
    points.push(point);
}

fn push_extremum(points: &mut Vec<ExtremumEstimate>, point: ExtremumEstimate) {
    if points
        .last()
        .is_some_and(|previous| (previous.x - point.x).abs() < 1e-5)
    {
        return;
    }
    points.push(point);
}

#[cfg(test)]
mod tests {
    use super::*;
    use graphcalc_parser::parse_expression;

    #[test]
    fn breaks_discontinuity_at_asymptote() {
        let expr = parse_expression("1/x").unwrap();
        let series = sample_cartesian(
            &expr,
            &EvalContext::new(),
            &GraphViewport::new(-1.0, 1.0, -10.0, 10.0, 200),
            "x",
        );

        assert!(series.segments.len() >= 2);
        assert!(series.skipped_points > 0);
    }

    #[test]
    fn finds_polynomial_roots() {
        let expr = parse_expression("x^2-1").unwrap();
        let roots = find_roots(
            &expr,
            &EvalContext::new(),
            &GraphViewport::new(-2.0, 2.0, -2.0, 2.0, 400),
            "x",
        );

        assert!(roots.iter().any(|root| (root.x + 1.0).abs() < 1e-6));
        assert!(roots.iter().any(|root| (root.x - 1.0).abs() < 1e-6));
    }

    #[test]
    fn finds_graph_intersections() {
        let lhs = parse_expression("x").unwrap();
        let rhs = parse_expression("2-x").unwrap();

        let intersections = find_intersections(
            &lhs,
            &rhs,
            &EvalContext::new(),
            &GraphViewport::new(-2.0, 4.0, -2.0, 4.0, 400),
            "x",
        );

        assert!(
            intersections
                .iter()
                .any(|point| { (point.x - 1.0).abs() < 1e-6 && (point.y - 1.0).abs() < 1e-6 })
        );
    }

    #[test]
    fn finds_quadratic_minimum() {
        let expr = parse_expression("x^2").unwrap();

        let extrema = find_extrema(
            &expr,
            &EvalContext::new(),
            &GraphViewport::new(-2.0, 2.0, -1.0, 4.0, 400),
            "x",
        );

        assert!(
            extrema
                .iter()
                .any(|point| point.kind == ExtremumKind::Minimum && point.x.abs() < 1e-5)
        );
    }
}
