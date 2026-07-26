use eframe::egui::{self, Color32, ComboBox, RichText};
use graphcalc_cas::{
    CasError, MAX_TAYLOR_ORDER, SymbolicExpr, collect_polynomial, differentiate, expand,
    factor_polynomial, integrate_basic, limit, simplify, solve_polynomial_zero, taylor_series,
};
use graphcalc_evaluator::format_number;
use graphcalc_parser::parse_expression;

#[derive(Debug)]
pub struct CasPanelState {
    operation: CasOperation,
    expression: String,
    variable: String,
    limit_point: f64,
    series_about: f64,
    series_order: usize,
    status: String,
    status_is_error: bool,
    history: Vec<CasHistoryEntry>,
}

impl Default for CasPanelState {
    fn default() -> Self {
        Self {
            operation: CasOperation::Simplify,
            expression: "x^2 - 5*x + 6".to_owned(),
            variable: "x".to_owned(),
            limit_point: 0.0,
            series_about: 0.0,
            series_order: 3,
            status: "ready".to_owned(),
            status_is_error: false,
            history: Vec::new(),
        }
    }
}

impl CasPanelState {
    pub fn show(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new("CAS")
            .default_open(false)
            .show(ui, |ui| {
                self.show_controls(ui);
                self.show_history(ui);
            });
    }

    fn show_controls(&mut self, ui: &mut egui::Ui) {
        ComboBox::from_id_salt("cas_operation")
            .selected_text(self.operation.label())
            .show_ui(ui, |ui| {
                for operation in CasOperation::all() {
                    ui.selectable_value(&mut self.operation, operation, operation.label());
                }
            });

        let response = ui.add(
            egui::TextEdit::singleline(&mut self.expression)
                .desired_width(f32::INFINITY)
                .hint_text("expression"),
        );
        let enter_pressed =
            response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));

        if self.operation.needs_variable() {
            egui::Grid::new("cas_variable_grid")
                .num_columns(2)
                .spacing([8.0, 4.0])
                .show(ui, |ui| {
                    ui.label("variable");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.variable).desired_width(f32::INFINITY),
                    );
                    ui.end_row();

                    if self.operation == CasOperation::Limit {
                        ui.label("point");
                        ui.add(egui::DragValue::new(&mut self.limit_point).speed(0.1));
                        ui.end_row();
                    }

                    if self.operation == CasOperation::Series {
                        ui.label("about");
                        ui.add(egui::DragValue::new(&mut self.series_about).speed(0.1));
                        ui.end_row();

                        ui.label("order");
                        ui.add(egui::DragValue::new(&mut self.series_order).speed(1.0));
                        ui.end_row();
                    }
                });
        }

        if ui.button("Run").clicked() || enter_pressed {
            self.run_selected();
        }

        let color = if self.status_is_error {
            Color32::from_rgb(255, 150, 120)
        } else {
            Color32::from_rgb(170, 215, 185)
        };
        ui.label(RichText::new(&self.status).color(color));
    }

    fn show_history(&self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new("CAS History")
            .default_open(false)
            .show(ui, |ui| {
                for item in self.history.iter().rev().take(8) {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(item.operation.label());
                        ui.monospace(&item.expression);
                    });
                    ui.label(RichText::new(&item.output).color(Color32::from_rgb(170, 215, 185)));
                    ui.add_space(2.0);
                }
            });
    }

    fn run_selected(&mut self) {
        match run_cas_operation(
            self.operation,
            &self.expression,
            &self.variable,
            self.limit_point,
            self.series_about,
            self.series_order,
        ) {
            Ok(output) => {
                self.status = output.clone();
                self.status_is_error = false;
                self.history.push(CasHistoryEntry {
                    operation: self.operation,
                    expression: self.expression.trim().to_owned(),
                    output,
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
enum CasOperation {
    Simplify,
    Expand,
    Differentiate,
    Integrate,
    Collect,
    Factor,
    Solve,
    Limit,
    Series,
}

impl CasOperation {
    fn all() -> [Self; 9] {
        [
            Self::Simplify,
            Self::Expand,
            Self::Differentiate,
            Self::Integrate,
            Self::Collect,
            Self::Factor,
            Self::Solve,
            Self::Limit,
            Self::Series,
        ]
    }

    fn label(self) -> &'static str {
        match self {
            Self::Simplify => "Simplify",
            Self::Expand => "Expand",
            Self::Differentiate => "Differentiate",
            Self::Integrate => "Integrate",
            Self::Collect => "Collect",
            Self::Factor => "Factor",
            Self::Solve => "Solve",
            Self::Limit => "Limit",
            Self::Series => "Series",
        }
    }

    fn needs_variable(self) -> bool {
        !matches!(self, Self::Simplify | Self::Expand)
    }
}

#[derive(Debug, Clone)]
struct CasHistoryEntry {
    operation: CasOperation,
    expression: String,
    output: String,
}

fn run_cas_operation(
    operation: CasOperation,
    source: &str,
    variable: &str,
    limit_point: f64,
    series_about: f64,
    series_order: usize,
) -> Result<String, String> {
    let source = source.trim();
    if source.is_empty() {
        return Err("expression is empty".to_owned());
    }

    let expr = parse_symbolic(source)?;
    match operation {
        CasOperation::Simplify => Ok(simplify(&expr).to_string()),
        CasOperation::Expand => Ok(expand(&expr).to_string()),
        CasOperation::Differentiate => {
            let variable = validate_variable(variable)?;
            format_symbolic_result(differentiate(&expr, variable))
        }
        CasOperation::Integrate => {
            let variable = validate_variable(variable)?;
            format_symbolic_result(integrate_basic(&expr, variable))
        }
        CasOperation::Collect => {
            let variable = validate_variable(variable)?;
            format_symbolic_result(collect_polynomial(&expr, variable))
        }
        CasOperation::Factor => {
            let variable = validate_variable(variable)?;
            format_symbolic_result(factor_polynomial(&expr, variable))
        }
        CasOperation::Solve => {
            let variable = validate_variable(variable)?;
            solve_polynomial_zero(&expr, variable)
                .map(format_roots)
                .map_err(format_cas_error)
        }
        CasOperation::Limit => {
            let variable = validate_variable(variable)?;
            format_symbolic_result(limit(&expr, variable, limit_point))
        }
        CasOperation::Series => {
            let variable = validate_variable(variable)?;
            if series_order > MAX_TAYLOR_ORDER {
                return Err(format!("series order must be at most {MAX_TAYLOR_ORDER}"));
            }
            format_symbolic_result(taylor_series(&expr, variable, series_about, series_order))
        }
    }
}

fn parse_symbolic(source: &str) -> Result<SymbolicExpr, String> {
    let parsed = parse_expression(source).map_err(|error| format!("parse error: {error}"))?;
    SymbolicExpr::try_from(&parsed).map_err(format_cas_error)
}

fn format_symbolic_result(result: Result<SymbolicExpr, CasError>) -> Result<String, String> {
    result
        .map(|expr| expr.to_string())
        .map_err(format_cas_error)
}

fn format_roots(roots: Vec<f64>) -> String {
    if roots.is_empty() {
        "no real roots".to_owned()
    } else {
        roots
            .iter()
            .map(|value| format_number(*value))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

fn format_cas_error(error: CasError) -> String {
    format!("CAS error: {error}")
}

fn validate_variable(variable: &str) -> Result<&str, String> {
    let variable = variable.trim();
    let Some(first) = variable.chars().next() else {
        return Err("variable is required".to_owned());
    };

    if !(first == '_' || first.is_alphabetic())
        || !variable
            .chars()
            .skip(1)
            .all(|ch| ch == '_' || ch.is_alphanumeric())
    {
        return Err("variable must be an identifier".to_owned());
    }

    Ok(variable)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn differentiates_expression() {
        let output = run_cas_operation(
            CasOperation::Differentiate,
            "x^3 + sin(x)",
            "x",
            0.0,
            0.0,
            3,
        )
        .unwrap();

        assert_eq!(output, "3*x^2 + cos(x)");
    }

    #[test]
    fn solves_quadratic() {
        let output =
            run_cas_operation(CasOperation::Solve, "x^2 - 5*x + 6", "x", 0.0, 0.0, 3).unwrap();

        assert_eq!(output, "2, 3");
    }

    #[test]
    fn rejects_missing_variable() {
        let error = run_cas_operation(CasOperation::Solve, "x^2 - 1", "", 0.0, 0.0, 3).unwrap_err();

        assert_eq!(error, "variable is required");
    }
}
