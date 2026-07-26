mod cas_panel;
mod geometry_panel;

use cas_panel::CasPanelState;
use eframe::egui::{self, Color32, RichText, Stroke};
use egui_plot::{HLine, Legend, Line, Plot, PlotBounds, Points, VLine};
use geometry_panel::GeometryPanelState;
use graphcalc_ast::Expr;
use graphcalc_evaluator::{AngleMode, EvalContext, format_number, format_numeric};
use graphcalc_graph::{
    GraphViewport, find_roots, integrate_trapezoid, sample_cartesian, sample_derivative,
};
use graphcalc_parser::parse_expression;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1280.0, 820.0]),
        ..Default::default()
    };

    eframe::run_native(
        "GraphCalc",
        options,
        Box::new(|cc| Ok(Box::new(GraphCalcApp::new(cc)))),
    )
}

struct GraphCalcApp {
    cas: CasPanelState,
    geometry: GeometryPanelState,
    context: EvalContext,
    input: String,
    status: String,
    history: Vec<HistoryEntry>,
    graphs: Vec<GraphEntry>,
    viewport: GraphViewport,
    reset_plot_bounds: bool,
    show_crosshair: bool,
    show_roots: bool,
    next_graph_id: usize,
    selected_graph_id: Option<usize>,
    integral_start: f64,
    integral_end: f64,
    integral_result: Option<String>,
    pointer: Option<(f64, f64)>,
    decimal_places: usize,
    clicked_point: Option<ClickedPoint>,
}

impl GraphCalcApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        let mut app = Self {
            cas: CasPanelState::default(),
            geometry: GeometryPanelState::default(),
            context: EvalContext::new(),
            input: "sin(x)".to_owned(),
            status: "ready".to_owned(),
            history: Vec::new(),
            graphs: Vec::new(),
            viewport: GraphViewport::default(),
            reset_plot_bounds: true,
            show_crosshair: true,
            show_roots: true,
            next_graph_id: 0,
            selected_graph_id: None,
            integral_start: 0.0,
            integral_end: 1.0,
            integral_result: None,
            pointer: None,
            decimal_places: 4,
            clicked_point: None,
        };
        app.add_graph_from_source("sin(x)");
        app.add_graph_from_source("cos(x)");
        app
    }

    fn evaluate_input(&mut self) {
        let source = self.input.trim().to_owned();
        if source.is_empty() {
            return;
        }

        match parse_expression(&source) {
            Ok(expr) => match self.context.evaluate(&expr) {
                Ok(output) => {
                    let output_text = output.to_string();
                    self.status = output_text.clone();
                    self.history.push(HistoryEntry {
                        input: source,
                        output: output_text,
                    });
                }
                Err(error) => {
                    self.status = format!("evaluation error: {error}");
                }
            },
            Err(error) => {
                self.status = format!("parse error: {error}");
            }
        }
    }

    fn plot_input(&mut self) {
        let source = self.input.trim().to_owned();
        if source.is_empty() {
            return;
        }

        match GraphEntry::new(
            self.next_graph_id,
            source.clone(),
            color_for(self.next_graph_id),
        ) {
            Ok(entry) => {
                self.selected_graph_id = Some(entry.id);
                self.next_graph_id += 1;
                self.graphs.push(entry);
                self.status = format!("plotted {source}");
            }
            Err(error) => {
                self.status = error;
            }
        }
    }

    fn add_graph_from_source(&mut self, source: &str) {
        if let Ok(entry) = GraphEntry::new(
            self.next_graph_id,
            source.to_owned(),
            color_for(self.next_graph_id),
        ) {
            self.selected_graph_id = Some(entry.id);
            self.next_graph_id += 1;
            self.graphs.push(entry);
        }
    }

    fn selected_graph(&self) -> Option<&GraphEntry> {
        self.selected_graph_id
            .and_then(|id| self.graphs.iter().find(|entry| entry.id == id))
            .or_else(|| self.graphs.iter().find(|entry| entry.expr.is_some()))
    }

    fn format_coordinate(&self, value: f64) -> String {
        format_number_with_decimals(value, self.decimal_places)
    }

    fn show_sidebar(&mut self, ui: &mut egui::Ui) {
        ui.vertical(|ui| {
            ui.heading("GraphCalc");
            ui.add_space(4.0);
            self.show_input(ui);
            ui.separator();
            self.cas.show(ui);
            ui.separator();
            self.geometry.show(ui);
            ui.separator();
            self.show_angle_mode(ui);
            ui.separator();
            self.show_viewport_controls(ui);
            ui.separator();
            self.show_graph_controls(ui);
            ui.separator();
            self.show_analysis(ui);
            ui.separator();
            self.show_variables(ui);
            ui.separator();
            self.show_history(ui);
        });
    }

    fn show_input(&mut self, ui: &mut egui::Ui) {
        let response = ui.add(
            egui::TextEdit::singleline(&mut self.input)
                .desired_width(f32::INFINITY)
                .hint_text("expression"),
        );
        let enter_pressed =
            response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));

        ui.horizontal(|ui| {
            if ui.button("Eval").clicked() || enter_pressed {
                self.evaluate_input();
            }
            if ui.button("Plot").clicked() {
                self.plot_input();
            }
            if ui.button("Clear").clicked() {
                self.input.clear();
            }
        });

        ui.label(RichText::new(&self.status).color(Color32::from_rgb(210, 220, 230)));
    }

    fn show_angle_mode(&mut self, ui: &mut egui::Ui) {
        ui.label("Angle");
        let mut mode = self.context.angle_mode();
        ui.horizontal(|ui| {
            ui.radio_value(&mut mode, AngleMode::Radian, "rad");
            ui.radio_value(&mut mode, AngleMode::Degree, "deg");
            ui.radio_value(&mut mode, AngleMode::Gradian, "grad");
        });
        if mode != self.context.angle_mode() {
            self.context.set_angle_mode(mode);
        }
    }

    fn show_viewport_controls(&mut self, ui: &mut egui::Ui) {
        ui.label("Viewport");
        let mut changed = false;
        egui::Grid::new("viewport_grid")
            .num_columns(2)
            .spacing([8.0, 4.0])
            .show(ui, |ui| {
                ui.label("x min");
                changed |= ui
                    .add(egui::DragValue::new(&mut self.viewport.x_min).speed(0.1))
                    .changed();
                ui.end_row();

                ui.label("x max");
                changed |= ui
                    .add(egui::DragValue::new(&mut self.viewport.x_max).speed(0.1))
                    .changed();
                ui.end_row();

                ui.label("y min");
                changed |= ui
                    .add(egui::DragValue::new(&mut self.viewport.y_min).speed(0.1))
                    .changed();
                ui.end_row();

                ui.label("y max");
                changed |= ui
                    .add(egui::DragValue::new(&mut self.viewport.y_max).speed(0.1))
                    .changed();
                ui.end_row();
            });

        changed |= ui
            .add(egui::Slider::new(&mut self.viewport.samples, 200..=5000).text("samples"))
            .changed();

        ui.horizontal(|ui| {
            if ui.button("Apply").clicked() || changed {
                self.viewport = self.viewport.normalized();
                self.reset_plot_bounds = true;
            }
            if ui.button("Reset").clicked() {
                self.viewport = GraphViewport::default();
                self.reset_plot_bounds = true;
            }
        });

        ui.checkbox(&mut self.show_crosshair, "crosshair");
        ui.checkbox(&mut self.show_roots, "roots");

        ui.separator();
        ui.label("Display");
        ui.add(egui::Slider::new(&mut self.decimal_places, 0..=10).text("decimal places"));
    }

    fn show_graph_controls(&mut self, ui: &mut egui::Ui) {
        ui.label("Graphs");
        let mut remove_index = None;

        for (index, entry) in self.graphs.iter_mut().enumerate() {
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut entry.visible, "");
                    let selected = self.selected_graph_id == Some(entry.id);
                    if ui
                        .selectable_label(selected, RichText::new("■").color(entry.color))
                        .clicked()
                    {
                        self.selected_graph_id = Some(entry.id);
                    }
                    if ui.button("x").clicked() {
                        remove_index = Some(index);
                    }
                });

                let response = ui.add(
                    egui::TextEdit::singleline(&mut entry.source)
                        .desired_width(f32::INFINITY)
                        .hint_text("f(x)"),
                );
                if response.changed() {
                    entry.reparse();
                }
                ui.checkbox(&mut entry.show_derivative, "derivative");
                if let Some(error) = &entry.error {
                    ui.label(RichText::new(error).color(Color32::from_rgb(255, 150, 120)));
                }
            });
        }

        if let Some(index) = remove_index {
            let removed = self.graphs.remove(index);
            if self.selected_graph_id == Some(removed.id) {
                self.selected_graph_id = self.graphs.first().map(|entry| entry.id);
            }
        }
    }

    fn show_analysis(&mut self, ui: &mut egui::Ui) {
        ui.label("Analysis");
        let Some((source, expr)) = self
            .selected_graph()
            .map(|entry| (entry.source.clone(), entry.expr.clone()))
        else {
            ui.label("no graph selected");
            return;
        };

        ui.label(format!("selected: {source}"));
        if let Some(expr) = &expr {
            let roots = find_roots(expr, &self.context, &self.viewport, "x");
            if roots.is_empty() {
                ui.label("roots: none in view");
            } else {
                let root_text = roots
                    .iter()
                    .take(5)
                    .map(|root| format_number(root.x))
                    .collect::<Vec<_>>()
                    .join(", ");
                ui.label(format!("roots: {root_text}"));
            }

            let mut compute_integral = false;
            egui::Grid::new("integral_grid")
                .num_columns(2)
                .spacing([8.0, 4.0])
                .show(ui, |ui| {
                    ui.label("a");
                    ui.add(egui::DragValue::new(&mut self.integral_start).speed(0.1));
                    ui.end_row();
                    ui.label("b");
                    ui.add(egui::DragValue::new(&mut self.integral_end).speed(0.1));
                    ui.end_row();
                });
            if ui.button("Integrate").clicked() {
                compute_integral = true;
            }
            if compute_integral {
                self.integral_result = Some(
                    match integrate_trapezoid(
                        expr,
                        &self.context,
                        "x",
                        self.integral_start,
                        self.integral_end,
                        2048,
                    ) {
                        Ok(value) => format_number(value),
                        Err(error) => format!("error: {error}"),
                    },
                );
            }
            if let Some(result) = &self.integral_result {
                ui.label(format!("area: {result}"));
            }
        }
    }

    fn show_variables(&self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new("Variables")
            .default_open(true)
            .show(ui, |ui| {
                let mut variables: Vec<_> = self.context.variables().iter().collect();
                variables.sort_by(|(left, _), (right, _)| left.cmp(right));
                for (name, value) in variables {
                    ui.horizontal(|ui| {
                        ui.monospace(name);
                        ui.label(format_numeric(*value));
                    });
                }
            });
    }

    fn show_history(&self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new("History")
            .default_open(false)
            .show(ui, |ui| {
                for item in self.history.iter().rev().take(20) {
                    ui.monospace(&item.input);
                    ui.label(RichText::new(&item.output).color(Color32::from_rgb(170, 215, 185)));
                    ui.add_space(2.0);
                }
            });
    }

    fn show_plot(&mut self, ui: &mut egui::Ui) {
        let viewport = self.viewport.normalized();
        let plot = Plot::new("graphcalc_plot")
            .legend(Legend::default())
            .show_crosshair(false)
            .include_x(0.0)
            .include_y(0.0)
            .default_x_bounds(viewport.x_min, viewport.x_max)
            .default_y_bounds(viewport.y_min, viewport.y_max)
            .min_size(egui::vec2(400.0, 360.0));

        let mut clicked_in_plot = false;
        let mut clicked_coords: Option<(f64, f64)> = None;

        plot.show(ui, |plot_ui| {
            if self.reset_plot_bounds {
                plot_ui.set_plot_bounds(PlotBounds::from_min_max(
                    [viewport.x_min, viewport.y_min],
                    [viewport.x_max, viewport.y_max],
                ));
                self.reset_plot_bounds = false;
            }

            let bounds = plot_ui.plot_bounds();
            let current_viewport = GraphViewport::new(
                bounds.min()[0],
                bounds.max()[0],
                bounds.min()[1],
                bounds.max()[1],
                self.viewport.samples,
            );

            plot_ui.hline(HLine::new("x-axis", 0.0).color(Color32::from_gray(95)));
            plot_ui.vline(VLine::new("y-axis", 0.0).color(Color32::from_gray(95)));

            for entry in &self.graphs {
                if !entry.visible {
                    continue;
                }
                let Some(expr) = &entry.expr else {
                    continue;
                };

                let series = sample_cartesian(expr, &self.context, &current_viewport, "x");
                for (segment_index, segment) in series.segments.into_iter().enumerate() {
                    let name = if segment_index == 0 {
                        entry.source.clone()
                    } else {
                        format!("{} #{segment_index}", entry.source)
                    };
                    plot_ui.line(Line::new(name, segment).color(entry.color).width(2.0));
                }

                if entry.show_derivative {
                    let derivative = sample_derivative(expr, &self.context, &current_viewport, "x");
                    for (segment_index, segment) in derivative.segments.into_iter().enumerate() {
                        let color = Color32::from_rgba_unmultiplied(
                            entry.color.r(),
                            entry.color.g(),
                            entry.color.b(),
                            150,
                        );
                        let name = if segment_index == 0 {
                            format!("d/dx {}", entry.source)
                        } else {
                            format!("d/dx {} #{segment_index}", entry.source)
                        };
                        plot_ui.line(Line::new(name, segment).color(color).width(1.2));
                    }
                }

                if self.show_roots {
                    let points = find_roots(expr, &self.context, &current_viewport, "x")
                        .into_iter()
                        .map(|root| [root.x, 0.0])
                        .collect::<Vec<_>>();
                    if !points.is_empty() {
                        plot_ui.points(
                            Points::new(format!("roots {}", entry.source), points)
                                .color(entry.color)
                                .radius(4.0),
                        );
                    }
                }
            }

            self.geometry.draw(plot_ui);

            if let Some(pointer) = plot_ui.pointer_coordinate() {
                self.pointer = Some((pointer.x, pointer.y));
                if self.show_crosshair {
                    let stroke = Stroke::new(1.0, Color32::from_rgb(120, 150, 175));
                    plot_ui.vline(VLine::new("cursor x", pointer.x).stroke(stroke));
                    plot_ui.hline(HLine::new("cursor y", pointer.y).stroke(stroke));
                }
                if plot_ui.ctx().input(|i| i.pointer.primary_clicked()) {
                    clicked_in_plot = true;
                    clicked_coords = Some((pointer.x, pointer.y));
                }
            } else {
                self.pointer = None;
            }

            let bounds = plot_ui.plot_bounds();
            self.viewport = GraphViewport::new(
                bounds.min()[0],
                bounds.max()[0],
                bounds.min()[1],
                bounds.max()[1],
                self.viewport.samples,
            );
        });

        if clicked_in_plot {
            if let Some((x, y)) = clicked_coords {
                self.clicked_point = Some(ClickedPoint { x, y });
            }
        }

        self.show_trace(ui);
    }

    fn show_trace(&self, ui: &mut egui::Ui) {
        let mut content_displayed = false;

        if let Some(ClickedPoint { x, y }) = self.clicked_point {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(format!(
                        "clicked: x={}, y={}",
                        self.format_coordinate(x),
                        self.format_coordinate(y)
                    ))
                    .strong(),
                );
            });
            content_displayed = true;
        }

        let Some((x, y)) = self.pointer else {
            return;
        };

        if content_displayed {
            ui.separator();
        }

        ui.horizontal_wrapped(|ui| {
            ui.label(format!(
                "cursor: x={}, y={}",
                self.format_coordinate(x),
                self.format_coordinate(y)
            ));
            for entry in self.graphs.iter().filter(|entry| entry.visible) {
                let Some(expr) = &entry.expr else {
                    continue;
                };
                let mut context = self.context.clone();
                let value = context
                    .set_variable("x", x)
                    .and_then(|()| context.evaluate_numeric(expr));
                if let Ok(value) = value {
                    ui.label(
                        RichText::new(format!(
                            "{}={}",
                            entry.source,
                            self.format_coordinate(value)
                        ))
                        .color(entry.color),
                    );
                }
            }
        });
    }
}

impl eframe::App for GraphCalcApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::left("graphcalc_sidebar")
            .resizable(true)
            .default_size(340.0)
            .size_range(280.0..=460.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.show_sidebar(ui));
            });

        egui::CentralPanel::default().show(ui, |ui| {
            self.show_plot(ui);
        });
    }
}

struct HistoryEntry {
    input: String,
    output: String,
}

struct ClickedPoint {
    x: f64,
    y: f64,
}

struct GraphEntry {
    id: usize,
    source: String,
    expr: Option<Expr>,
    error: Option<String>,
    visible: bool,
    show_derivative: bool,
    color: Color32,
}

impl GraphEntry {
    fn new(id: usize, source: String, color: Color32) -> Result<Self, String> {
        let mut entry = Self {
            id,
            source,
            expr: None,
            error: None,
            visible: true,
            show_derivative: false,
            color,
        };
        entry.reparse();
        if let Some(error) = &entry.error {
            Err(error.clone())
        } else {
            Ok(entry)
        }
    }

    fn reparse(&mut self) {
        match parse_expression(&self.source) {
            Ok(Expr::Assignment { .. }) => {
                self.expr = None;
                self.error = Some("assignments cannot be plotted directly".to_owned());
            }
            Ok(expr) => {
                self.expr = Some(expr);
                self.error = None;
            }
            Err(error) => {
                self.expr = None;
                self.error = Some(format!("parse error: {error}"));
            }
        }
    }
}

fn format_number_with_decimals(value: f64, decimal_places: usize) -> String {
    let value = if value == -0.0 { 0.0 } else { value };
    if !value.is_finite() {
        return value.to_string();
    }

    let abs = value.abs();
    if abs == 0.0 {
        return "0".to_owned();
    }

    if (1e-6..1e12).contains(&abs) {
        format!("{:.prec$}", value, prec = decimal_places)
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    } else {
        format_number(value)
    }
}

fn color_for(index: usize) -> Color32 {
    const COLORS: [Color32; 8] = [
        Color32::from_rgb(95, 175, 255),
        Color32::from_rgb(255, 180, 90),
        Color32::from_rgb(135, 220, 145),
        Color32::from_rgb(235, 110, 135),
        Color32::from_rgb(210, 165, 255),
        Color32::from_rgb(95, 215, 210),
        Color32::from_rgb(245, 225, 105),
        Color32::from_rgb(190, 200, 215),
    ];
    COLORS[index % COLORS.len()]
}
