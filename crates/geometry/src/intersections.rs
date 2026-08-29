use crate::primitives::{Circle, GeometryError, Line, Point, Segment, nearly_zero};

/// Computes the intersection point of two infinite lines.
///
/// # Errors
///
/// Returns an error for parallel or degenerate lines.
///
/// # Examples
///
/// ```
/// use graphcalc_geometry::{line_line_intersection, Line, Point};
///
/// let a = Line::from_points(Point::new(0.0, 0.0), Point::new(1.0, 0.0)).unwrap();
/// let b = Line::from_points(Point::new(0.0, 0.0), Point::new(0.0, 1.0)).unwrap();
/// assert_eq!(line_line_intersection(a, b).unwrap(), Point::new(0.0, 0.0));
/// ```
pub fn line_line_intersection(first: Line, second: Line) -> Result<Point, GeometryError> {
    let denominator = first.direction.cross(second.direction);
    if nearly_zero(denominator) {
        return Err(GeometryError::Degenerate(
            "parallel lines do not have a unique intersection".to_owned(),
        ));
    }

    let delta = second.point - first.point;
    let t = delta.cross(second.direction) / denominator;
    Ok(first.at(t))
}

/// Computes the intersection point of two closed segments when it is unique.
///
/// # Errors
///
/// Returns an error for parallel segments or when their infinite-line
/// intersection is outside either segment.
///
/// # Examples
///
/// ```
/// use graphcalc_geometry::{segment_segment_intersection, Point, Segment};
///
/// let a = Segment::new(Point::new(0.0, 0.0), Point::new(1.0, 1.0));
/// let b = Segment::new(Point::new(0.0, 1.0), Point::new(1.0, 0.0));
/// assert_eq!(segment_segment_intersection(a, b).unwrap(), Point::new(0.5, 0.5));
/// ```
pub fn segment_segment_intersection(
    first: Segment,
    second: Segment,
) -> Result<Point, GeometryError> {
    let point = line_line_intersection(first.line()?, second.line()?)?;
    if point_on_segment(point, first) && point_on_segment(point, second) {
        Ok(point)
    } else {
        Err(GeometryError::Degenerate(
            "segments do not intersect at a unique point".to_owned(),
        ))
    }
}

/// Computes intersections between an infinite line and a circle.
///
/// # Examples
///
/// ```
/// use graphcalc_geometry::{line_circle_intersections, Circle, Line, Point};
///
/// let line = Line::from_points(Point::new(-2.0, 0.0), Point::new(2.0, 0.0)).unwrap();
/// let circle = Circle::new(Point::new(0.0, 0.0), 1.0).unwrap();
/// assert_eq!(line_circle_intersections(line, circle).len(), 2);
/// ```
#[must_use]
pub fn line_circle_intersections(line: Line, circle: Circle) -> Vec<Point> {
    let delta = line.point - circle.center;
    let a = line.direction.dot(line.direction);
    let b = 2.0 * delta.dot(line.direction);
    let c = delta.dot(delta) - circle.radius * circle.radius;
    let discriminant = b * b - 4.0 * a * c;

    if discriminant < -1e-9 {
        return Vec::new();
    }
    if nearly_zero(discriminant) {
        return vec![line.at(-b / (2.0 * a))];
    }

    let sqrt_discriminant = discriminant.sqrt();
    let t1 = (-b - sqrt_discriminant) / (2.0 * a);
    let t2 = (-b + sqrt_discriminant) / (2.0 * a);
    vec![line.at(t1), line.at(t2)]
}

/// Computes intersections between two circles.
///
/// # Examples
///
/// ```
/// use graphcalc_geometry::{circle_circle_intersections, Circle, Point};
///
/// let a = Circle::new(Point::new(0.0, 0.0), 1.0).unwrap();
/// let b = Circle::new(Point::new(1.0, 0.0), 1.0).unwrap();
/// assert_eq!(circle_circle_intersections(a, b).len(), 2);
/// ```
#[must_use]
pub fn circle_circle_intersections(first: Circle, second: Circle) -> Vec<Point> {
    let center_delta = second.center - first.center;
    let distance = center_delta.length();
    if nearly_zero(distance)
        || distance > first.radius + second.radius + 1e-9
        || distance < (first.radius - second.radius).abs() - 1e-9
    {
        return Vec::new();
    }

    let a = (first.radius * first.radius - second.radius * second.radius + distance * distance)
        / (2.0 * distance);
    let h_squared = first.radius * first.radius - a * a;
    if h_squared < -1e-9 {
        return Vec::new();
    }

    let unit = center_delta / distance;
    let base = first.center + unit * a;
    if nearly_zero(h_squared) {
        return vec![base];
    }

    let offset = unit.perp() * h_squared.sqrt();
    vec![base + offset, base + offset * -1.0]
}

/// Computes tangent points from an external point to a circle.
///
/// # Examples
///
/// ```
/// use graphcalc_geometry::{tangent_points_from_point_to_circle, Circle, Point};
///
/// let circle = Circle::new(Point::new(0.0, 0.0), 1.0).unwrap();
/// assert_eq!(tangent_points_from_point_to_circle(Point::new(2.0, 0.0), circle).len(), 2);
/// ```
#[must_use]
pub fn tangent_points_from_point_to_circle(point: Point, circle: Circle) -> Vec<Point> {
    if nearly_zero(circle.radius) {
        return Vec::new();
    }

    let delta = point - circle.center;
    let distance_squared = delta.length_squared();
    let radius_squared = circle.radius * circle.radius;
    if distance_squared <= radius_squared + 1e-9 {
        return Vec::new();
    }

    let distance = distance_squared.sqrt();
    let base_distance = radius_squared / distance;
    let height = (radius_squared - base_distance * base_distance).sqrt();
    let unit = delta / distance;
    let base = circle.center + unit * base_distance;
    let offset = unit.perp() * height;
    vec![base + offset, base + offset * -1.0]
}

fn point_on_segment(point: Point, segment: Segment) -> bool {
    let min_x = segment.start.x.min(segment.end.x) - 1e-9;
    let max_x = segment.start.x.max(segment.end.x) + 1e-9;
    let min_y = segment.start.y.min(segment.end.y) - 1e-9;
    let max_y = segment.start.y.max(segment.end.y) + 1e-9;
    let area = (point - segment.start).cross(segment.end - segment.start);
    nearly_zero(area)
        && point.x >= min_x
        && point.x <= max_x
        && point.y >= min_y
        && point.y <= max_y
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_radius_circle_has_no_unique_tangent_points() {
        let circle = Circle::new(Point::new(0.0, 0.0), 0.0).unwrap();

        assert!(tangent_points_from_point_to_circle(Point::new(2.0, 0.0), circle).is_empty());
    }
}
