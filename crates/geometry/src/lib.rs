//! Computational geometry primitives for GraphCalc.
//!
//! This crate contains pure geometry data structures and algorithms. It has no
//! rendering, GUI, or graph dependency, so geometric computations remain easy
//! to test and reuse.

mod intersections;
mod primitives;
mod scene;
mod transform;

pub use intersections::{
    circle_circle_intersections, line_circle_intersections, line_line_intersection,
    segment_segment_intersection, tangent_points_from_point_to_circle,
};
pub use primitives::{
    Circle, GeometryError, Line, Point, Polygon, Ray, Segment, Vector, nearly_equal,
};
pub use scene::{GeometryScene, PointDefinition, PointId, TransformDefinition};
pub use transform::Transform;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measures_polygon_area_and_perimeter() {
        let polygon = Polygon::new(vec![
            Point::new(0.0, 0.0),
            Point::new(4.0, 0.0),
            Point::new(4.0, 3.0),
        ])
        .unwrap();

        assert!(nearly_equal(polygon.area(), 6.0));
        assert!(nearly_equal(polygon.perimeter(), 12.0));
    }

    #[test]
    fn intersects_two_lines() {
        let first = Line::from_points(Point::new(0.0, 0.0), Point::new(1.0, 1.0)).unwrap();
        let second = Line::from_points(Point::new(0.0, 1.0), Point::new(1.0, 0.0)).unwrap();

        assert_eq!(
            line_line_intersection(first, second).unwrap(),
            Point::new(0.5, 0.5)
        );
    }

    #[test]
    fn intersects_line_and_circle() {
        let line = Line::from_points(Point::new(-2.0, 0.0), Point::new(2.0, 0.0)).unwrap();
        let circle = Circle::new(Point::new(0.0, 0.0), 1.0).unwrap();

        let intersections = line_circle_intersections(line, circle);
        assert_eq!(intersections.len(), 2);
        assert!(intersections.contains(&Point::new(-1.0, 0.0)));
        assert!(intersections.contains(&Point::new(1.0, 0.0)));
    }

    #[test]
    fn applies_transformations() {
        let transform =
            Transform::translation(2.0, 3.0).then(Transform::rotation(std::f64::consts::FRAC_PI_2));
        let point = transform.apply_point(Point::new(1.0, 0.0));

        assert!(nearly_equal(point.x, -3.0));
        assert!(nearly_equal(point.y, 3.0));
    }

    #[test]
    fn dependent_points_update_when_inputs_change() {
        let mut scene = GeometryScene::new();
        let a = scene.add_free_point(Point::new(0.0, 0.0));
        let b = scene.add_free_point(Point::new(2.0, 0.0));
        let midpoint = scene.add_midpoint(a, b).unwrap();

        assert_eq!(scene.point(midpoint).unwrap(), Point::new(1.0, 0.0));
        scene.set_free_point(b, Point::new(4.0, 0.0)).unwrap();
        assert_eq!(scene.point(midpoint).unwrap(), Point::new(2.0, 0.0));
    }
}
