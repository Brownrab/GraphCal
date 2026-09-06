//! Formatting utilities for LaTeX and plain-text matrix representations.

use std::fmt::Display;

use crate::elimination::EliminationHistory;
use crate::matrix::Matrix;
use crate::vector::Vector;

/// Formats a matrix as a LaTeX `pmatrix` block.
pub fn to_latex_matrix<T: Display>(matrix: &Matrix<T>) -> String {
    let mut out = String::from("\\begin{pmatrix}\n");
    for r in 0..matrix.rows() {
        out.push_str("  ");
        for c in 0..matrix.cols() {
            if c > 0 {
                out.push_str(" & ");
            }
            out.push_str(&format!("{}", matrix[(r, c)]));
        }
        if r + 1 < matrix.rows() {
            out.push_str(" \\\\\n");
        } else {
            out.push('\n');
        }
    }
    out.push_str("\\end{pmatrix}");
    out
}

/// Formats a column vector as a LaTeX `pmatrix` block.
pub fn to_latex_vector<T: Display>(vector: &Vector<T>) -> String {
    let mut out = String::from("\\begin{pmatrix}\n");
    for (i, elem) in vector.as_slice().iter().enumerate() {
        out.push_str(&format!("  {elem}"));
        if i + 1 < vector.len() {
            out.push_str(" \\\\\n");
        } else {
            out.push('\n');
        }
    }
    out.push_str("\\end{pmatrix}");
    out
}

/// Formats a matrix as an aligned Unicode grid string.
#[allow(clippy::needless_range_loop)]
pub fn to_grid_string<T: Display>(matrix: &Matrix<T>) -> String {
    let rows = matrix.rows();
    let cols = matrix.cols();

    // Compute maximum width per column
    let mut col_widths = vec![0; cols];
    let mut str_entries = vec![vec![String::new(); cols]; rows];

    for r in 0..rows {
        for c in 0..cols {
            let s = format!("{}", matrix[(r, c)]);
            col_widths[c] = col_widths[c].max(s.len());
            str_entries[r][c] = s;
        }
    }

    let mut out = String::new();
    for r in 0..rows {
        let (left_bracket, right_bracket) = if rows == 1 {
            ("[", "]")
        } else if r == 0 {
            ("┌", "┐")
        } else if r == rows - 1 {
            ("└", "┘")
        } else {
            ("│", "│")
        };

        out.push_str(left_bracket);
        out.push(' ');
        for c in 0..cols {
            let s = &str_entries[r][c];
            let width = col_widths[c];
            out.push_str(&format!("{s:>width$}"));
            if c + 1 < cols {
                out.push_str("  ");
            }
        }
        out.push(' ');
        out.push_str(right_bracket);
        if r + 1 < rows {
            out.push('\n');
        }
    }
    out
}

/// Formats step-by-step narration of Gaussian or Gauss-Jordan elimination history.
pub fn format_elimination_history<T: Display>(history: &EliminationHistory<T>) -> String {
    let mut out = String::new();
    out.push_str("Initial Matrix:\n");
    out.push_str(&to_grid_string(&history.initial));
    out.push_str("\n\n");

    for (i, step) in history.steps.iter().enumerate() {
        let desc = match &step.operation {
            crate::elimination::RowOperation::Swap { description, .. }
            | crate::elimination::RowOperation::Scale { description, .. }
            | crate::elimination::RowOperation::AddScaledRow { description, .. } => description,
        };
        out.push_str(&format!("Step {}: {}\n", i + 1, desc));
        out.push_str(&to_grid_string(&step.matrix));
        out.push_str("\n\n");
    }

    out.push_str("Final Result:\n");
    out.push_str(&to_grid_string(&history.final_matrix));
    out
}
