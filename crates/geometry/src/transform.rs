use crate::primitives::{Line, Point, Vector};

/// A 2D affine transform represented as a homogeneous 3x3 matrix.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform {
    matrix: [[f64; 3]; 3],
}

impl Transform {
    /// Identity transform.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_geometry::{Point, Transform};
    ///
    /// assert_eq!(Transform::identity().apply_point(Point::new(1.0, 2.0)), Point::new(1.0, 2.0));
    /// ```
    #[must_use]
    pub fn identity() -> Self {
        Self {
            matrix: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        }
    }

    /// Translation transform.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_geometry::{Point, Transform};
    ///
    /// assert_eq!(Transform::translation(1.0, 2.0).apply_point(Point::new(3.0, 4.0)), Point::new(4.0, 6.0));
    /// ```
    #[must_use]
    pub fn translation(dx: f64, dy: f64) -> Self {
        Self {
            matrix: [[1.0, 0.0, dx], [0.0, 1.0, dy], [0.0, 0.0, 1.0]],
        }
    }

    /// Rotation around the origin.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_geometry::{nearly_equal, Point, Transform};
    ///
    /// let p = Transform::rotation(std::f64::consts::FRAC_PI_2).apply_point(Point::new(1.0, 0.0));
    /// assert!(nearly_equal(p.x, 0.0));
    /// ```
    #[must_use]
    pub fn rotation(radians: f64) -> Self {
        let (sin, cos) = radians.sin_cos();
        Self {
            matrix: [[cos, -sin, 0.0], [sin, cos, 0.0], [0.0, 0.0, 1.0]],
        }
    }

    /// Non-uniform scaling around the origin.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_geometry::{Point, Transform};
    ///
    /// assert_eq!(Transform::scaling(2.0, 3.0).apply_point(Point::new(1.0, 1.0)), Point::new(2.0, 3.0));
    /// ```
    #[must_use]
    pub fn scaling(sx: f64, sy: f64) -> Self {
        Self {
            matrix: [[sx, 0.0, 0.0], [0.0, sy, 0.0], [0.0, 0.0, 1.0]],
        }
    }

    /// Reflection across an infinite line.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_geometry::{Line, Point, Transform};
    ///
    /// let line = Line::from_points(Point::new(0.0, 0.0), Point::new(1.0, 0.0)).unwrap();
    /// assert_eq!(Transform::reflection(line).apply_point(Point::new(1.0, 2.0)), Point::new(1.0, -2.0));
    /// ```
    #[must_use]
    pub fn reflection(line: Line) -> Self {
        let angle = line.direction.y.atan2(line.direction.x);
        Self::translation(line.point.x, line.point.y)
            .then(Self::rotation(angle))
            .then(Self::scaling(1.0, -1.0))
            .then(Self::rotation(-angle))
            .then(Self::translation(-line.point.x, -line.point.y))
    }

    /// Returns a transform that applies `self`, then `next`.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_geometry::{Point, Transform};
    ///
    /// let p = Transform::translation(1.0, 0.0).then(Transform::translation(0.0, 2.0)).apply_point(Point::new(0.0, 0.0));
    /// assert_eq!(p, Point::new(1.0, 2.0));
    /// ```
    #[must_use]
    pub fn then(self, next: Self) -> Self {
        next.combine(self)
    }

    /// Applies this transform to a point.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_geometry::{Point, Transform};
    ///
    /// assert_eq!(Transform::translation(1.0, 0.0).apply_point(Point::new(2.0, 0.0)), Point::new(3.0, 0.0));
    /// ```
    #[must_use]
    pub fn apply_point(self, point: Point) -> Point {
        Point::new(
            self.matrix[0][0] * point.x + self.matrix[0][1] * point.y + self.matrix[0][2],
            self.matrix[1][0] * point.x + self.matrix[1][1] * point.y + self.matrix[1][2],
        )
    }

    /// Applies this transform to a vector, ignoring translation.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_geometry::{Transform, Vector};
    ///
    /// assert_eq!(Transform::scaling(2.0, 3.0).apply_vector(Vector::new(1.0, 1.0)), Vector::new(2.0, 3.0));
    /// ```
    #[must_use]
    pub fn apply_vector(self, vector: Vector) -> Vector {
        Vector::new(
            self.matrix[0][0] * vector.x + self.matrix[0][1] * vector.y,
            self.matrix[1][0] * vector.x + self.matrix[1][1] * vector.y,
        )
    }

    fn combine(self, rhs: Self) -> Self {
        let mut matrix = [[0.0; 3]; 3];
        for (row, output_row) in matrix.iter_mut().enumerate() {
            for (column, output) in output_row.iter_mut().enumerate() {
                *output = (0..3)
                    .map(|inner| self.matrix[row][inner] * rhs.matrix[inner][column])
                    .sum();
            }
        }
        Self { matrix }
    }
}
