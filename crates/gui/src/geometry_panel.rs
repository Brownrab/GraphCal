use eframe::egui::{self, Color32, ComboBox, RichText};
use egui_plot::{Line, PlotUi, Points};
use graphcalc_evaluator::format_number;
use graphcalc_geometry::{
    Circle, Line as GeometryLine, Point, Segment, circle_circle_intersections,
    line_circle_intersections, line_line_intersection, segment_segment_intersection,
    tangent_points_from_point_to_circle,
};

const CONSTRUCTION_COLOR: Color32 = Color32::from_rgb(105, 190, 255);
const RESULT_COLOR: Color32 = Color32::from_rgb(255, 205, 105);
const POINT_COLOR: Color32 = Color32::from_rgb(170, 225, 185);
const CIRCLE_SAMPLES: usize = 96;

#[derive(Debug)]
pub struct GeometryPanelState {
    operation: GeometryOperation,
    point_a: Point,
    point_b: Point,
    point_c: Point,
    point_d: Point,
    radius_a: f64,
    radius_b: f64,
    status: String,
    status_is_error: bool,
    drawing: GeometryDrawing,
    history: Vec<GeometryHistoryEntry>,
}

impl Default for GeometryPanelState {
    fn default() -> Self {
        Self {
            operation: GeometryOperation::Distance,
            point_a: Point::new(0.0, 0.0),
            point_b: Point::new(3.0, 4.0),
            point_c: Point::new(0.0, 4.0),
            point_d: Point::new(4.0, 0.0),
            radius_a: 3.0,
            radius_b: 3.0,
            status: "ready".to_owned(),
            status_is_error: false,
            drawing: GeometryDrawing::default(),
            history: Vec::new(),
        }
    }
}

impl GeometryPanelState {
    pub fn show(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new("Geometry")
            .default_open(false)
            .show(ui, |ui| {
                self.show_controls(ui);
                self.show_history(ui);
            });
    }

    pub fn draw(&self, plot_ui: &mut PlotUi<'_>) {
        for segment in &self.drawing.construction_segments {
            plot_ui.line(
                Line::new("geometry construction", segment_points(*segment))
                    .color(CONSTRUCTION_COLOR)
                    .width(1.5),
            );
        }

        for circle in &self.drawing.construction_circles {
            plot_ui.line(
                Line::new("geometry circle", circle_points(*circle))
                    .color(CONSTRUCTION_COLOR)
                    .width(1.5),
            );
        }

        for segment in &self.drawing.result_segments {
            plot_ui.line(
                Line::new("geometry result", segment_points(*segment))
                    .color(RESULT_COLOR)
                    .width(2.0),
            );
        }

        if !self.drawing.points.is_empty() {
            let points = self
                .drawing
                .points
                .iter()
                .map(|point| [point.x, point.y])
                .collect::<Vec<_>>();
            plot_ui.points(
                Points::new("geometry points", points)
                    .color(POINT_COLOR)
                    .radius(5.0),
            );
        }
    }

    fn show_controls(&mut self, ui: &mut egui::Ui) {
        ComboBox::from_id_salt("geometry_operation")
            .selected_text(self.operation.label())
            .show_ui(ui, |ui| {
                for operation in GeometryOperation::all() {
                    ui.selectable_value(&mut self.operation, operation, operation.label());
                }
            });

        egui::Grid::new("geometry_points_grid")
            .num_columns(3)
            .spacing([8.0, 4.0])
            .show(ui, |ui| match self.operation {
                GeometryOperation::Distance | GeometryOperation::Midpoint => {
                    show_point_input(ui, "A", &mut self.point_a);
                    show_point_input(ui, "B", &mut self.point_b);
                }
                GeometryOperation::LineIntersection | GeometryOperation::SegmentIntersection => {
                    show_point_input(ui, "A", &mut self.point_a);
                    show_point_input(ui, "B", &mut self.point_b);
                    show_point_input(ui, "C", &mut self.point_c);
                    show_point_input(ui, "D", &mut self.point_d);
                }
                GeometryOperation::LineCircleIntersection => {
                    show_point_input(ui, "line A", &mut self.point_a);
                    show_point_input(ui, "line B", &mut self.point_b);
                    show_point_input(ui, "center", &mut self.point_c);
                    show_radius_input(ui, "radius", &mut self.radius_a);
                }
                GeometryOperation::CircleIntersection => {
                    show_point_input(ui, "center A", &mut self.point_a);
                    show_radius_input(ui, "radius A", &mut self.radius_a);
                    show_point_input(ui, "center B", &mut self.point_b);
                    show_radius_input(ui, "radius B", &mut self.radius_b);
                }
                GeometryOperation::Tangents => {
                    show_point_input(ui, "point", &mut self.point_a);
                    show_point_input(ui, "center", &mut self.point_b);
                    show_radius_input(ui, "radius", &mut self.radius_a);
                }
            });

        ui.horizontal(|ui| {
            if ui.button("Run").clicked() {
                self.run_selected();
            }
            if ui.button("Clear drawing").clicked() {
                self.drawing = GeometryDrawing::default();
                self.status = "drawing cleared".to_owned();
                self.status_is_error = false;
            }
        });

        let color = if self.status_is_error {
            Color32::from_rgb(255, 150, 120)
        } else {
            Color32::from_rgb(170, 215, 185)
        };
        ui.label(RichText::new(&self.status).color(color));
    }

    fn show_history(&self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new("Geometry History")
            .default_open(false)
            .show(ui, |ui| {
                for item in self.history.iter().rev().take(8) {
                    ui.label(item.operation.label());
                    ui.label(RichText::new(&item.output).color(Color32::from_rgb(170, 215, 185)));
                    ui.add_space(2.0);
                }
            });
    }

    fn run_selected(&mut self) {
        match run_geometry_operation(
            self.operation,
            self.point_a,
            self.point_b,
            self.point_c,
            self.point_d,
            self.radius_a,
            self.radius_b,
        ) {
            Ok(output) => {
                self.status = output.status.clone();
                self.status_is_error = false;
                self.drawing = output.drawing;
                self.history.push(GeometryHistoryEntry {
                    operation: self.operation,
                    output: output.status,
                });
            }
            Err(error) => {
                self.status = error;
                self.status_is_error = true;
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GeometryOperation {
    Distance,
    Midpoint,
    LineIntersection,
    SegmentIntersection,
    LineCircleIntersection,
    CircleIntersection,
    Tangents,
}

impl GeometryOperation {
    fn all() -> [Self; 7] {
        [
            Self::Distance,
            Self::Midpoint,
            Self::LineIntersection,
            Self::SegmentIntersection,
            Self::LineCircleIntersection,
            Self::CircleIntersection,
            Self::Tangents,
        ]
    }

    fn label(self) -> &'static str {
        match self {
            Self::Distance => "Distance",
            Self::Midpoint => "Midpoint",
            Self::LineIntersection => "Line intersection",
            Self::SegmentIntersection => "Segment intersection",
            Self::LineCircleIntersection => "Line-circle intersection",
            Self::CircleIntersection => "Circle intersection",
            Self::Tangents => "Tangents to circle",
        }
    }
}

#[derive(Debug, Default)]
struct GeometryDrawing {
    construction_segments: Vec<(Point, Point)>,
    construction_circles: Vec<Circle>,
    result_segments: Vec<(Point, Point)>,
    points: Vec<Point>,
}

#[derive(Debug)]
struct GeometryOutput {
    status: String,
    drawing: GeometryDrawing,
}

#[derive(Debug)]
struct GeometryHistoryEntry {
    operation: GeometryOperation,
    output: String,
}

fn show_point_input(ui: &mut egui::Ui, label: &str, point: &mut Point) {
    ui.label(label);
    ui.add(egui::DragValue::new(&mut point.x).speed(0.1).prefix("x "));
    ui.add(egui::DragValue::new(&mut point.y).speed(0.1).prefix("y "));
    ui.end_row();
}

fn show_radius_input(ui: &mut egui::Ui, label: &str, radius: &mut f64) {
    ui.label(label);
    ui.add(egui::DragValue::new(radius).speed(0.1));
    ui.end_row();
}

fn run_geometry_operation(
    operation: GeometryOperation,
    point_a: Point,
    point_b: Point,
    point_c: Point,
    point_d: Point,
    radius_a: f64,
    radius_b: f64,
) -> Result<GeometryOutput, String> {
    match operation {
        GeometryOperation::Distance => {
            validate_points(&[point_a, point_b])?;
            Ok(GeometryOutput {
                status: format!("distance = {}", format_number(point_a.distance_to(point_b))),
                drawing: GeometryDrawing {
                    construction_segments: vec![(point_a, point_b)],
                    points: vec![point_a, point_b],
                    ..Default::default()
                },
            })
        }
        GeometryOperation::Midpoint => {
            validate_points(&[point_a, point_b])?;
            let midpoint = point_a.midpoint(point_b);
            Ok(GeometryOutput {
                status: format!("midpoint = {}", format_point(midpoint)),
                drawing: GeometryDrawing {
                    construction_segments: vec![(point_a, point_b)],
                    points: vec![point_a, point_b, midpoint],
                    ..Default::default()
                },
            })
        }
        GeometryOperation::LineIntersection => {
            validate_points(&[point_a, point_b, point_c, point_d])?;
            let first = geometry_line(point_a, point_b)?;
            let second = geometry_line(point_c, point_d)?;
            let intersection =
                line_line_intersection(first, second).map_err(format_geometry_error)?;
            Ok(GeometryOutput {
                status: format!("intersection = {}", format_point(intersection)),
                drawing: GeometryDrawing {
                    construction_segments: vec![(point_a, point_b), (point_c, point_d)],
                    points: vec![point_a, point_b, point_c, point_d, intersection],
                    ..Default::default()
                },
            })
        }
        GeometryOperation::SegmentIntersection => {
            validate_points(&[point_a, point_b, point_c, point_d])?;
            let intersection = segment_segment_intersection(
                Segment::new(point_a, point_b),
                Segment::new(point_c, point_d),
            )
            .map_err(format_geometry_error)?;
            Ok(GeometryOutput {
                status: format!("intersection = {}", format_point(intersection)),
                drawing: GeometryDrawing {
                    construction_segments: vec![(point_a, point_b), (point_c, point_d)],
                    points: vec![point_a, point_b, point_c, point_d, intersection],
                    ..Default::default()
                },
            })
        }
        GeometryOperation::LineCircleIntersection => {
            validate_points(&[point_a, point_b, point_c])?;
            let line = geometry_line(point_a, point_b)?;
            let circle = geometry_circle(point_c, radius_a)?;
            let intersections = line_circle_intersections(line, circle);
            let status = format_point_list("intersections", &intersections);
            Ok(GeometryOutput {
                status,
                drawing: GeometryDrawing {
                    construction_segments: vec![(point_a, point_b)],
                    construction_circles: vec![circle],
                    points: with_construction_points(&[point_a, point_b, point_c], intersections),
                    ..Default::default()
                },
            })
        }
        GeometryOperation::CircleIntersection => {
            validate_points(&[point_a, point_b])?;
            let first = geometry_circle(point_a, radius_a)?;
            let second = geometry_circle(point_b, radius_b)?;
            let intersections = circle_circle_intersections(first, second);
            let status = format_point_list("intersections", &intersections);
            Ok(GeometryOutput {
                status,
                drawing: GeometryDrawing {
                    construction_circles: vec![first, second],
                    points: with_construction_points(&[point_a, point_b], intersections),
                    ..Default::default()
                },
            })
        }
        GeometryOperation::Tangents => {
            validate_points(&[point_a, point_b])?;
            let circle = geometry_circle(point_b, radius_a)?;
            let tangents = tangent_points_from_point_to_circle(point_a, circle);
            let status = format_point_list("tangent points", &tangents);
            let result_segments = tangents
                .iter()
                .copied()
                .map(|tangent| (point_a, tangent))
                .collect();
            Ok(GeometryOutput {
                status,
                drawing: GeometryDrawing {
                    construction_circles: vec![circle],
                    result_segments,
                    points: with_construction_points(&[point_a, point_b], tangents),
                    ..Default::default()
                },
            })
        }
    }
}

fn geometry_line(start: Point, end: Point) -> Result<GeometryLine, String> {
    GeometryLine::from_points(start, end).map_err(format_geometry_error)
}

fn geometry_circle(center: Point, radius: f64) -> Result<Circle, String> {
    if !radius.is_finite() {
        return Err("radius must be finite".to_owned());
    }
    Circle::new(center, radius).map_err(format_geometry_error)
}

fn validate_points(points: &[Point]) -> Result<(), String> {
    if points
        .iter()
        .all(|point| point.x.is_finite() && point.y.is_finite())
    {
        Ok(())
    } else {
        Err("coordinates must be finite".to_owned())
    }
}

fn format_point_list(label: &str, points: &[Point]) -> String {
    if points.is_empty() {
        format!("{label}: none")
    } else {
        let formatted = points
            .iter()
            .copied()
            .map(format_point)
            .collect::<Vec<_>>()
            .join("; ");
        format!("{label}: {formatted}")
    }
}

fn with_construction_points(construction: &[Point], result: Vec<Point>) -> Vec<Point> {
    let mut points = construction.to_vec();
    points.extend(result);
    points
}

fn format_point(point: Point) -> String {
    format!("({}, {})", format_number(point.x), format_number(point.y))
}

fn format_geometry_error(error: graphcalc_geometry::GeometryError) -> String {
    format!("geometry error: {error}")
}

fn segment_points((start, end): (Point, Point)) -> Vec<[f64; 2]> {
    vec![[start.x, start.y], [end.x, end.y]]
}

fn circle_points(circle: Circle) -> Vec<[f64; 2]> {
    (0..=CIRCLE_SAMPLES)
        .map(|index| {
            let angle = std::f64::consts::TAU * index as f64 / CIRCLE_SAMPLES as f64;
            [
                circle.center.x + circle.radius * angle.cos(),
                circle.center.y + circle.radius * angle.sin(),
            ]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measures_distance_and_creates_a_segment() {
        let output = run_geometry_operation(
            GeometryOperation::Distance,
            Point::new(0.0, 0.0),
            Point::new(3.0, 4.0),
            Point::new(0.0, 0.0),
            Point::new(0.0, 0.0),
            1.0,
            1.0,
        )
        .unwrap();

        assert_eq!(output.status, "distance = 5");
        assert_eq!(output.drawing.construction_segments.len(), 1);
    }

    #[test]
    fn finds_circle_intersections() {
        let output = run_geometry_operation(
            GeometryOperation::CircleIntersection,
            Point::new(0.0, 0.0),
            Point::new(1.0, 0.0),
            Point::new(0.0, 0.0),
            Point::new(0.0, 0.0),
            1.0,
            1.0,
        )
        .unwrap();

        assert!(output.status.starts_with("intersections: (0.5,"));
        assert_eq!(output.drawing.points.len(), 4);
    }

    #[test]
    fn rejects_non_finite_coordinates() {
        let error = run_geometry_operation(
            GeometryOperation::Distance,
            Point::new(f64::NAN, 0.0),
            Point::new(1.0, 0.0),
            Point::new(0.0, 0.0),
            Point::new(0.0, 0.0),
            1.0,
            1.0,
        )
        .unwrap_err();

        assert_eq!(error, "coordinates must be finite");
    }
}
