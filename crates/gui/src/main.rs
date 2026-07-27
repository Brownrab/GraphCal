mod cas_panel;
mod geometry_panel;

use std::collections::{BTreeMap, BTreeSet};

use cas_panel::CasPanelState;
use eframe::egui::{self, Color32, RichText, Stroke};
use egui_plot::{HLine, Legend, Line, Plot, PlotBounds, PlotPoint, Points, Text, VLine};
use geometry_panel::GeometryPanelState;
use graphcalc_ast::{AssignmentTarget, Expr};
use graphcalc_evaluator::{
    AngleMode, DisplayMode, EvalContext, format_eval_output, format_number, format_numeric_with_mode,
};
use graphcalc_graph::{
    ExtremumKind, GraphViewport, find_extrema, find_intersections, find_roots, find_y_intercept,
    integrate_trapezoid, sample_cartesian, sample_derivative,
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
    sliders: BTreeMap<String, SliderState>,
    table: TableState,
    viewport: GraphViewport,
    reset_plot_bounds: bool,
    show_crosshair: bool,
    show_roots: bool,
    show_intersections: bool,
    show_extrema: bool,
    show_y_intercepts: bool,
    next_graph_id: usize,
    selected_graph_id: Option<usize>,
    integral_start: f64,
    integral_end: f64,
    integral_result: Option<String>,
    pointer: Option<(f64, f64)>,
    decimal_places: usize,
    clicked_point: Option<ClickedPoint>,
    selected_special_point: Option<SpecialPoint>,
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
            sliders: BTreeMap::new(),
            table: TableState::default(),
            viewport: GraphViewport::default(),
            reset_plot_bounds: true,
            show_crosshair: true,
            show_roots: true,
            show_intersections: true,
            show_extrema: true,
            show_y_intercepts: true,
            next_graph_id: 0,
            selected_graph_id: None,
            integral_start: 0.0,
            integral_end: 1.0,
            integral_result: None,
            pointer: None,
            decimal_places: 4,
            clicked_point: None,
            selected_special_point: None,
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

        let normalized = normalize_math_source(&source);
        match parse_expression(&normalized) {
            Ok(expr) => match self.context.evaluate(&expr) {
                Ok(output) => {
                    let output_text =
                        format_eval_output(&output, self.context.display_mode());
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
                self.ensure_sliders_for_graphs();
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
            self.ensure_sliders_for_graphs();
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
            self.show_sliders(ui);
            ui.separator();
            self.show_analysis(ui);
            ui.separator();
            self.show_table(ui);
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
        let plot_shortcut = response.has_focus()
            && ui.input(|input| input.modifiers.ctrl && input.key_pressed(egui::Key::Enter));

        ui.horizontal(|ui| {
            if ui.button("Eval").clicked() || enter_pressed {
                self.evaluate_input();
            }
            if ui.button("Plot").clicked() || plot_shortcut {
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

        ui.label("Display");
        let mut display_mode = self.context.display_mode();
        ui.horizontal(|ui| {
            ui.radio_value(&mut display_mode, DisplayMode::Decimal, "dec");
            ui.radio_value(&mut display_mode, DisplayMode::Fraction, "frac");
        });
        if display_mode != self.context.display_mode() {
            self.context.set_display_mode(display_mode);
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
        ui.checkbox(&mut self.show_y_intercepts, "y-intercepts");
        ui.checkbox(&mut self.show_intersections, "intersections");
        ui.checkbox(&mut self.show_extrema, "extrema");

        ui.separator();
        ui.label("Display");
        ui.add(egui::Slider::new(&mut self.decimal_places, 0..=10).text("decimal places"));
    }

    fn show_graph_controls(&mut self, ui: &mut egui::Ui) {
        ui.label("Graphs");
        let mut remove_index = None;
        let mut graph_changed = false;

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
                    graph_changed = true;
                }
                ui.checkbox(&mut entry.show_derivative, "derivative");
                if let Some(error) = &entry.error {
                    ui.label(RichText::new(error).color(Color32::from_rgb(255, 150, 120)));
                }
            });
        }

        if let Some(index) = remove_index {
            let removed = self.graphs.remove(index);
            graph_changed = true;
            if self.selected_graph_id == Some(removed.id) {
                self.selected_graph_id = self.graphs.first().map(|entry| entry.id);
            }
        }

        if graph_changed {
            self.ensure_sliders_for_graphs();
        }
    }

    fn show_sliders(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new("Sliders")
            .default_open(true)
            .show(ui, |ui| {
                if self.sliders.is_empty() {
                    ui.label("no free variables");
                    return;
                }

                let names = self.sliders.keys().cloned().collect::<Vec<_>>();
                for name in names {
                    let Some(slider) = self.sliders.get_mut(&name) else {
                        continue;
                    };

                    ui.horizontal(|ui| {
                        ui.monospace(&name);
                        let changed = ui
                            .add(
                                egui::Slider::new(&mut slider.value, slider.min..=slider.max)
                                    .step_by(slider.step)
                                    .show_value(true),
                            )
                            .changed();
                        if changed {
                            let _ = self.context.set_variable(&name, slider.value);
                        }
                    });

                    egui::Grid::new(format!("slider_bounds_{name}"))
                        .num_columns(6)
                        .spacing([4.0, 2.0])
                        .show(ui, |ui| {
                            ui.label("min");
                            ui.add(egui::DragValue::new(&mut slider.min).speed(0.1));
                            ui.label("max");
                            ui.add(egui::DragValue::new(&mut slider.max).speed(0.1));
                            ui.label("step");
                            ui.add(egui::DragValue::new(&mut slider.step).speed(0.01));
                            slider.step = slider.step.abs().max(0.001);
                            if slider.min > slider.max {
                                std::mem::swap(&mut slider.min, &mut slider.max);
                            }
                            slider.value = slider.value.clamp(slider.min, slider.max);
                            let _ = self.context.set_variable(&name, slider.value);
                            ui.end_row();
                        });
                }
            });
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

            if self.show_y_intercepts {
                if let Some(intercept) = find_y_intercept(expr, &self.context, "x") {
                    ui.label(format!("y-intercept: {}", format_number(intercept.y)));
                }
            }

            if self.show_extrema {
                let extrema = find_extrema(expr, &self.context, &self.viewport, "x");
                if !extrema.is_empty() {
                    let text = extrema
                        .iter()
                        .take(5)
                        .map(|point| {
                            let prefix = match point.kind {
                                ExtremumKind::Minimum => "min",
                                ExtremumKind::Maximum => "max",
                            };
                            format!(
                                "{prefix} ({}, {})",
                                format_number(point.x),
                                format_number(point.y)
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("; ");
                    ui.label(format!("extrema: {text}"));
                }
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

    fn show_table(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new("Table")
            .default_open(false)
            .show(ui, |ui| {
                let Some((source, expr)) = self
                    .selected_graph()
                    .map(|entry| (entry.source.clone(), entry.expr.clone()))
                else {
                    ui.label("no graph selected");
                    return;
                };
                let Some(expr) = expr else {
                    ui.label("selected graph is invalid");
                    return;
                };

                ui.label(format!("selected: {source}"));
                egui::Grid::new("table_controls")
                    .num_columns(2)
                    .spacing([8.0, 4.0])
                    .show(ui, |ui| {
                        ui.label("x start");
                        ui.add(egui::DragValue::new(&mut self.table.x_start).speed(0.1));
                        ui.end_row();
                        ui.label("step");
                        ui.add(egui::DragValue::new(&mut self.table.step).speed(0.1));
                        self.table.step = self.table.step.abs().max(0.001);
                        ui.end_row();
                        ui.label("rows");
                        ui.add(egui::Slider::new(&mut self.table.rows, 2..=24));
                        ui.end_row();
                    });

                egui::Grid::new("selected_graph_table")
                    .striped(true)
                    .num_columns(2)
                    .spacing([16.0, 2.0])
                    .show(ui, |ui| {
                        ui.strong("x");
                        ui.strong("y");
                        ui.end_row();
                        for row in 0..self.table.rows {
                            let x = self.table.x_start + row as f64 * self.table.step;
                            let y = evaluate_for_table(&expr, &self.context, x);
                            ui.monospace(self.format_coordinate(x));
                            match y {
                                Ok(value) => {
                                    ui.monospace(self.format_coordinate(value));
                                }
                                Err(error) => {
                                    ui.label(
                                        RichText::new(error)
                                            .color(Color32::from_rgb(255, 150, 120)),
                                    );
                                }
                            }
                            ui.end_row();
                        }
                    });
            });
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
                        ui.label(format_numeric_with_mode(value, self.context.display_mode()));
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
        let mut special_points = Vec::new();
        let mut hovered_special_point: Option<SpecialPoint> = None;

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

            let visible_graphs = self
                .graphs
                .iter()
                .filter(|entry| entry.visible)
                .filter_map(|entry| entry.expr.as_ref().map(|expr| (entry, expr)))
                .collect::<Vec<_>>();

            for (entry, expr) in &visible_graphs {
                if !entry.visible {
                    continue;
                }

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
                    let roots = find_roots(expr, &self.context, &current_viewport, "x");
                    let points = roots.iter().map(|root| [root.x, 0.0]).collect::<Vec<_>>();
                    if !points.is_empty() {
                        plot_ui.points(
                            Points::new(format!("roots {}", entry.source), points)
                                .color(entry.color)
                                .radius(4.0),
                        );
                    }
                    for root in roots {
                        special_points.push(SpecialPoint::new(
                            "x-intercept",
                            root.x,
                            0.0,
                            entry.color,
                        ));
                    }
                }

                if self.show_y_intercepts
                    && let Some(intercept) = find_y_intercept(expr, &self.context, "x")
                {
                    plot_ui.points(
                        Points::new(
                            format!("y-intercept {}", entry.source),
                            vec![[0.0, intercept.y]],
                        )
                        .color(entry.color)
                        .radius(4.5),
                    );
                    special_points.push(SpecialPoint::new(
                        "y-intercept",
                        0.0,
                        intercept.y,
                        entry.color,
                    ));
                }

                if self.show_extrema {
                    let extrema = find_extrema(expr, &self.context, &current_viewport, "x");
                    let points = extrema
                        .iter()
                        .map(|point| [point.x, point.y])
                        .collect::<Vec<_>>();
                    if !points.is_empty() {
                        plot_ui.points(
                            Points::new(format!("extrema {}", entry.source), points)
                                .color(entry.color)
                                .radius(5.0),
                        );
                    }
                    for point in extrema {
                        let label = match point.kind {
                            ExtremumKind::Minimum => "minimum",
                            ExtremumKind::Maximum => "maximum",
                        };
                        special_points.push(SpecialPoint::new(
                            label,
                            point.x,
                            point.y,
                            entry.color,
                        ));
                    }
                }
            }

            if self.show_intersections {
                for left_index in 0..visible_graphs.len() {
                    for right_index in left_index + 1..visible_graphs.len() {
                        let (left_entry, left_expr) = visible_graphs[left_index];
                        let (right_entry, right_expr) = visible_graphs[right_index];
                        let intersections = find_intersections(
                            left_expr,
                            right_expr,
                            &self.context,
                            &current_viewport,
                            "x",
                        );
                        let points = intersections
                            .iter()
                            .map(|point| [point.x, point.y])
                            .collect::<Vec<_>>();
                        if !points.is_empty() {
                            plot_ui.points(
                                Points::new(
                                    format!("{} ∩ {}", left_entry.source, right_entry.source),
                                    points,
                                )
                                .color(Color32::WHITE)
                                .radius(5.5),
                            );
                        }
                        for point in intersections {
                            special_points.push(SpecialPoint::new(
                                "intersection",
                                point.x,
                                point.y,
                                Color32::WHITE,
                            ));
                        }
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
                if let Some(point) =
                    nearest_special_point(&special_points, &current_viewport, pointer.x, pointer.y)
                {
                    let label = point.display_label();
                    plot_ui.points(
                        Points::new("active special point", vec![[point.x, point.y]])
                            .color(point.color)
                            .radius(7.0),
                    );
                    plot_ui.text(
                        Text::new(
                            "active special point label",
                            PlotPoint::new(point.x, point.y),
                            label,
                        )
                        .anchor(egui::Align2::LEFT_BOTTOM)
                        .color(point.color)
                        .highlight(true)
                        .allow_hover(false),
                    );
                    hovered_special_point = Some(point);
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
                if let Some(point) = nearest_special_point(&special_points, &self.viewport, x, y) {
                    self.clicked_point = Some(ClickedPoint {
                        x: point.x,
                        y: point.y,
                    });
                    self.selected_special_point = Some(point);
                } else {
                    self.clicked_point = Some(ClickedPoint { x, y });
                    self.selected_special_point = None;
                }
            }
        }

        self.show_trace(ui, hovered_special_point.as_ref());
    }

    fn show_trace(&self, ui: &mut egui::Ui, hovered_special_point: Option<&SpecialPoint>) {
        let mut content_displayed = false;

        if let Some(point) = hovered_special_point {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(point.display_label())
                        .color(point.color)
                        .strong(),
                );
            });
            content_displayed = true;
        }

        if let Some(ClickedPoint { x, y }) = self.clicked_point {
            if content_displayed {
                ui.separator();
            }
            ui.horizontal_wrapped(|ui| {
                let text = if let Some(point) = &self.selected_special_point {
                    RichText::new(point.display_label())
                        .color(point.color)
                        .strong()
                } else {
                    RichText::new(format!(
                        "clicked: x={}, y={}",
                        self.format_coordinate(x),
                        self.format_coordinate(y)
                    ))
                    .strong()
                };
                ui.label(text);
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

    fn ensure_sliders_for_graphs(&mut self) {
        let mut free_variables = BTreeSet::new();
        for entry in &self.graphs {
            let Some(expr) = &entry.expr else {
                continue;
            };
            collect_free_variables(expr, &mut free_variables);
        }
        free_variables.remove("x");

        self.sliders
            .retain(|name, _| free_variables.contains(name.as_str()));

        for name in free_variables {
            if self.context.variables().contains_key(&name) {
                continue;
            }
            let slider = self
                .sliders
                .entry(name.clone())
                .or_insert_with(SliderState::default);
            let _ = self.context.set_variable(&name, slider.value);
        }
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

#[derive(Clone)]
struct SpecialPoint {
    label: String,
    x: f64,
    y: f64,
    color: Color32,
}

impl SpecialPoint {
    fn new(label: impl Into<String>, x: f64, y: f64, color: Color32) -> Self {
        Self {
            label: label.into(),
            x,
            y,
            color,
        }
    }

    fn display_label(&self) -> String {
        format!(
            "{}: ({}, {})",
            self.label,
            format_special_coordinate(self.x),
            format_special_coordinate(self.y)
        )
    }
}

struct SliderState {
    value: f64,
    min: f64,
    max: f64,
    step: f64,
}

impl Default for SliderState {
    fn default() -> Self {
        Self {
            value: 1.0,
            min: -10.0,
            max: 10.0,
            step: 0.1,
        }
    }
}

struct TableState {
    x_start: f64,
    step: f64,
    rows: usize,
}

impl Default for TableState {
    fn default() -> Self {
        Self {
            x_start: -5.0,
            step: 1.0,
            rows: 11,
        }
    }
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
        match parse_plot_expression(&self.source) {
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

fn parse_plot_expression(source: &str) -> Result<Expr, String> {
    let normalized = normalize_math_source(source);
    match parse_expression(&normalized) {
        Ok(Expr::Assignment { target, value }) => match target {
            AssignmentTarget::Variable(name) if name == "y" => Ok(*value),
            AssignmentTarget::Function { parameters, .. }
                if parameters.len() == 1 && parameters[0] == "x" =>
            {
                Ok(*value)
            }
            _ => Err("only `y=...` or `f(x)=...` can be plotted as assignments".to_owned()),
        },
        Ok(expr) => Ok(expr),
        Err(error) => Err(format!("parse error: {error}")),
    }
}

fn normalize_math_source(source: &str) -> String {
    let mut output = String::new();
    for ch in source.chars() {
        match ch {
            '²' => output.push_str("^2"),
            '³' => output.push_str("^3"),
            '¹' => output.push_str("^1"),
            '⁰' => output.push_str("^0"),
            '⁴' => output.push_str("^4"),
            '⁵' => output.push_str("^5"),
            '⁶' => output.push_str("^6"),
            '⁷' => output.push_str("^7"),
            '⁸' => output.push_str("^8"),
            '⁹' => output.push_str("^9"),
            _ => output.push(ch),
        }
    }
    output
}

fn collect_free_variables(expr: &Expr, variables: &mut BTreeSet<String>) {
    match expr {
        Expr::Number(_) => {}
        Expr::Variable(name) => {
            if !is_builtin_symbol(name) {
                variables.insert(name.clone());
            }
        }
        Expr::Unary { rhs, .. } => collect_free_variables(rhs, variables),
        Expr::Binary { lhs, rhs, .. } => {
            collect_free_variables(lhs, variables);
            collect_free_variables(rhs, variables);
        }
        Expr::Factorial { value } => collect_free_variables(value, variables),
        Expr::FunctionCall { args, .. } => {
            for arg in args {
                collect_free_variables(arg, variables);
            }
        }
        Expr::Assignment { value, .. } => collect_free_variables(value, variables),
    }
}

fn is_builtin_symbol(name: &str) -> bool {
    matches!(
        name,
        "x" | "Ans" | "ans" | "pi" | "π" | "e" | "tau" | "τ" | "phi" | "φ"
    )
}

fn evaluate_for_table(expr: &Expr, context: &EvalContext, x: f64) -> Result<f64, String> {
    let mut local = context.clone();
    local
        .set_variable("x", x)
        .and_then(|()| local.evaluate_numeric(expr))
        .map_err(|error| error.to_string())
}

fn nearest_special_point(
    points: &[SpecialPoint],
    viewport: &GraphViewport,
    x: f64,
    y: f64,
) -> Option<SpecialPoint> {
    let viewport = viewport.normalized();
    let x_scale = (viewport.x_max - viewport.x_min).abs().max(1.0);
    let y_scale = (viewport.y_max - viewport.y_min).abs().max(1.0);
    let threshold = 0.025;

    points
        .iter()
        .filter_map(|point| {
            let dx = (point.x - x) / x_scale;
            let dy = (point.y - y) / y_scale;
            let distance = (dx * dx + dy * dy).sqrt();
            (distance <= threshold).then_some((distance, point.clone()))
        })
        .min_by(|(left, _), (right, _)| left.total_cmp(right))
        .map(|(_, point)| point)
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

fn format_special_coordinate(value: f64) -> String {
    format_number_with_decimals(value, 4)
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
