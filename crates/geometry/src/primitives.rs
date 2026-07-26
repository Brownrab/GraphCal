use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Floating-point tolerance used by geometry predicates.
pub const EPSILON: f64 = 1e-9;

/// Error returned by geometry constructors and scene operations.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum GeometryError {
    /// Two points are too close to define a line or nonzero vector.
    #[error("degenerate geometry: {0}")]
    Degenerate(String),
    /// A requested object id does not exist.
    #[error("unknown geometry object id {0}")]
    UnknownObject(usize),
    /// An operation was requested for the wrong object definition.
    #[error("invalid geometry object kind")]
    InvalidObjectKind,
}

/// A two-dimensional point.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Point {
    /// x coordinate.
    pub x: f64,
    /// y coordinate.
    pub y: f64,
}

impl Point {
    /// Creates a point.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_geometry::Point;
    ///
    /// assert_eq!(Point::new(1.0, 2.0).x, 1.0);
    /// ```
    #[must_use]
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// Returns the Euclidean distance to another point.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_geometry::Point;
    ///
    /// assert_eq!(Point::new(0.0, 0.0).distance_to(Point::new(3.0, 4.0)), 5.0);
    /// ```
    #[must_use]
    pub fn distance_to(self, other: Self) -> f64 {
        (self - other).length()
    }

    /// Returns the midpoint between two points.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_geometry::Point;
    ///
    /// assert_eq!(Point::new(0.0, 0.0).midpoint(Point::new(2.0, 0.0)), Point::new(1.0, 0.0));
    /// ```
    #[must_use]
    pub fn midpoint(self, other: Self) -> Self {
        Self::new((self.x + other.x) * 0.5, (self.y + other.y) * 0.5)
    }
}

impl std::ops::Add<Vector> for Point {
    type Output = Self;

    fn add(self, rhs: Vector) -> Self::Output {
        Self::new(self.x + rhs.x, self.y + rhs.y)
    }
}

impl std::ops::Sub<Point> for Point {
    type Output = Vector;

    fn sub(self, rhs: Point) -> Self::Output {
        Vector::new(self.x - rhs.x, self.y - rhs.y)
    }
}

/// A two-dimensional vector.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Vector {
    /// x component.
    pub x: f64,
    /// y component.
    pub y: f64,
}

impl Vector {
    /// Creates a vector.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_geometry::Vector;
    ///
    /// assert_eq!(Vector::new(1.0, 2.0).y, 2.0);
    /// ```
    #[must_use]
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// Returns the vector length.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_geometry::Vector;
    ///
    /// assert_eq!(Vector::new(3.0, 4.0).length(), 5.0);
    /// ```
    #[must_use]
    pub fn length(self) -> f64 {
        self.length_squared().sqrt()
    }

    /// Returns the squared vector length.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_geometry::Vector;
    ///
    /// assert_eq!(Vector::new(3.0, 4.0).length_squared(), 25.0);
    /// ```
    #[must_use]
    pub fn length_squared(self) -> f64 {
        self.x * self.x + self.y * self.y
    }

    /// Returns a normalized vector.
    ///
    /// # Errors
    ///
    /// Returns an error for near-zero vectors.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_geometry::Vector;
    ///
    /// let unit = Vector::new(2.0, 0.0).normalized().unwrap();
    /// assert_eq!(unit, Vector::new(1.0, 0.0));
    /// ```
    pub fn normalized(self) -> Result<Self, GeometryError> {
        let length = self.length();
        if nearly_zero(length) {
            return Err(GeometryError::Degenerate(
                "zero-length vector cannot be normalized".to_owned(),
            ));
        }
        Ok(self / length)
    }

    /// Dot product.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_geometry::Vector;
    ///
    /// assert_eq!(Vector::new(1.0, 2.0).dot(Vector::new(3.0, 4.0)), 11.0);
    /// ```
    #[must_use]
    pub fn dot(self, rhs: Self) -> f64 {
        self.x * rhs.x + self.y * rhs.y
    }

    /// 2D cross product magnitude.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_geometry::Vector;
    ///
    /// assert_eq!(Vector::new(1.0, 0.0).cross(Vector::new(0.0, 1.0)), 1.0);
    /// ```
    #[must_use]
    pub fn cross(self, rhs: Self) -> f64 {
        self.x * rhs.y - self.y * rhs.x
    }

    /// Returns the perpendicular vector rotated 90 degrees counterclockwise.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_geometry::Vector;
    ///
    /// assert_eq!(Vector::new(1.0, 0.0).perp(), Vector::new(0.0, 1.0));
    /// ```
    #[must_use]
    pub fn perp(self) -> Self {
        Self::new(-self.y, self.x)
    }
}

impl std::ops::Add for Vector {
    type Output = Self;

    fn add(self, rhs: Self) -> Self::Output {
        Self::new(self.x + rhs.x, self.y + rhs.y)
    }
}

impl std::ops::Sub for Vector {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self::Output {
        Self::new(self.x - rhs.x, self.y - rhs.y)
    }
}

impl std::ops::Mul<f64> for Vector {
    type Output = Self;

    fn mul(self, rhs: f64) -> Self::Output {
        Self::new(self.x * rhs, self.y * rhs)
    }
}

impl std::ops::Div<f64> for Vector {
    type Output = Self;

    fn div(self, rhs: f64) -> Self::Output {
        Self::new(self.x / rhs, self.y / rhs)
    }
}

/// Infinite line represented by a point and direction vector.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Line {
    /// A point on the line.
    pub point: Point,
    /// Nonzero direction vector.
    pub direction: Vector,
}

impl Line {
    /// Builds a line from two distinct points.
    ///
    /// # Errors
    ///
    /// Returns an error if both points are effectively equal.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_geometry::{Line, Point};
    ///
    /// assert!(Line::from_points(Point::new(0.0, 0.0), Point::new(1.0, 0.0)).is_ok());
    /// ```
    pub fn from_points(a: Point, b: Point) -> Result<Self, GeometryError> {
        let direction = b - a;
        if nearly_zero(direction.length()) {
            return Err(GeometryError::Degenerate(
                "line requires two distinct points".to_owned(),
            ));
        }
        Ok(Self {
            point: a,
            direction,
        })
    }

    /// Returns a point on the line at parameter `t`.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_geometry::{Line, Point};
    ///
    /// let line = Line::from_points(Point::new(0.0, 0.0), Point::new(1.0, 0.0)).unwrap();
    /// assert_eq!(line.at(2.0), Point::new(2.0, 0.0));
    /// ```
    #[must_use]
    pub fn at(self, t: f64) -> Point {
        self.point + self.direction * t
    }
}

/// Closed line segment.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Segment {
    /// Start point.
    pub start: Point,
    /// End point.
    pub end: Point,
}

impl Segment {
    /// Creates a segment.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_geometry::{Point, Segment};
    ///
    /// assert_eq!(Segment::new(Point::new(0.0, 0.0), Point::new(1.0, 0.0)).length(), 1.0);
    /// ```
    #[must_use]
    pub fn new(start: Point, end: Point) -> Self {
        Self { start, end }
    }

    /// Returns the segment length.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_geometry::{Point, Segment};
    ///
    /// assert_eq!(Segment::new(Point::new(0.0, 0.0), Point::new(3.0, 4.0)).length(), 5.0);
    /// ```
    #[must_use]
    pub fn length(self) -> f64 {
        self.start.distance_to(self.end)
    }

    /// Returns the segment midpoint.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_geometry::{Point, Segment};
    ///
    /// assert_eq!(Segment::new(Point::new(0.0, 0.0), Point::new(2.0, 0.0)).midpoint(), Point::new(1.0, 0.0));
    /// ```
    #[must_use]
    pub fn midpoint(self) -> Point {
        self.start.midpoint(self.end)
    }

    pub(crate) fn line(self) -> Result<Line, GeometryError> {
        Line::from_points(self.start, self.end)
    }
}

/// Half-line represented by an origin and direction.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Ray {
    /// Ray origin.
    pub origin: Point,
    /// Nonzero ray direction.
    pub direction: Vector,
}

/// Circle represented by center and radius.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Circle {
    /// Circle center.
    pub center: Point,
    /// Nonnegative radius.
    pub radius: f64,
}

impl Circle {
    /// Creates a circle.
    ///
    /// # Errors
    ///
    /// Returns an error for negative or non-finite radius.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_geometry::{Circle, Point};
    ///
    /// assert!(Circle::new(Point::new(0.0, 0.0), 1.0).is_ok());
    /// ```
    pub fn new(center: Point, radius: f64) -> Result<Self, GeometryError> {
        if !radius.is_finite() || radius < 0.0 {
            return Err(GeometryError::Degenerate(
                "circle radius must be nonnegative and finite".to_owned(),
            ));
        }
        Ok(Self { center, radius })
    }

    /// Returns the circumference.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_geometry::{Circle, Point};
    ///
    /// let circle = Circle::new(Point::new(0.0, 0.0), 2.0).unwrap();
    /// assert!(circle.circumference() > 12.0);
    /// ```
    #[must_use]
    pub fn circumference(self) -> f64 {
        std::f64::consts::TAU * self.radius
    }

    /// Returns the area.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_geometry::{Circle, Point};
    ///
    /// let circle = Circle::new(Point::new(0.0, 0.0), 2.0).unwrap();
    /// assert!(circle.area() > 12.0);
    /// ```
    #[must_use]
    pub fn area(self) -> f64 {
        std::f64::consts::PI * self.radius * self.radius
    }
}

/// Simple polygon represented by ordered vertices.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Polygon {
    vertices: Vec<Point>,
}

impl Polygon {
    /// Creates a polygon with at least three vertices.
    ///
    /// # Errors
    ///
    /// Returns an error when fewer than three vertices are supplied.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_geometry::{Point, Polygon};
    ///
    /// assert!(Polygon::new(vec![Point::new(0.0, 0.0), Point::new(1.0, 0.0), Point::new(0.0, 1.0)]).is_ok());
    /// ```
    pub fn new(vertices: Vec<Point>) -> Result<Self, GeometryError> {
        if vertices.len() < 3 {
            return Err(GeometryError::Degenerate(
                "polygon requires at least three vertices".to_owned(),
            ));
        }
        Ok(Self { vertices })
    }

    /// Returns polygon vertices.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_geometry::{Point, Polygon};
    ///
    /// let polygon = Polygon::new(vec![Point::new(0.0, 0.0), Point::new(1.0, 0.0), Point::new(0.0, 1.0)]).unwrap();
    /// assert_eq!(polygon.vertices().len(), 3);
    /// ```
    #[must_use]
    pub fn vertices(&self) -> &[Point] {
        &self.vertices
    }

    /// Returns the absolute polygon area using the shoelace formula.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_geometry::{Point, Polygon};
    ///
    /// let polygon = Polygon::new(vec![Point::new(0.0, 0.0), Point::new(2.0, 0.0), Point::new(0.0, 2.0)]).unwrap();
    /// assert_eq!(polygon.area(), 2.0);
    /// ```
    #[must_use]
    pub fn area(&self) -> f64 {
        signed_double_area(&self.vertices).abs() * 0.5
    }

    /// Returns polygon perimeter.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_geometry::{Point, Polygon};
    ///
    /// let polygon = Polygon::new(vec![Point::new(0.0, 0.0), Point::new(1.0, 0.0), Point::new(0.0, 1.0)]).unwrap();
    /// assert!(polygon.perimeter() > 3.0);
    /// ```
    #[must_use]
    pub fn perimeter(&self) -> f64 {
        self.vertices
            .iter()
            .zip(self.vertices.iter().cycle().skip(1))
            .take(self.vertices.len())
            .map(|(a, b)| a.distance_to(*b))
            .sum()
    }
}

/// Returns true when two finite values are approximately equal.
///
/// # Examples
///
/// ```
/// use graphcalc_geometry::nearly_equal;
///
/// assert!(nearly_equal(1.0, 1.0 + 1e-10));
/// ```
#[must_use]
pub fn nearly_equal(lhs: f64, rhs: f64) -> bool {
    (lhs - rhs).abs() <= EPSILON
}

pub(crate) fn nearly_zero(value: f64) -> bool {
    value.abs() <= EPSILON
}

fn signed_double_area(vertices: &[Point]) -> f64 {
    vertices
        .iter()
        .zip(vertices.iter().cycle().skip(1))
        .take(vertices.len())
        .map(|(a, b)| a.x * b.y - a.y * b.x)
        .sum()
}
