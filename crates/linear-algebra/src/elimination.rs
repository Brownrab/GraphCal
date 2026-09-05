//! Gaussian elimination, Gauss-Jordan elimination, and Row Echelon Forms.
//!
//! Tracks all elementary row operations to enable step-by-step mathematical visualization.

use serde::{Deserialize, Serialize};

use crate::error::LinearAlgebraError;
use crate::matrix::Matrix;
use crate::scalar::Scalar;

/// An elementary row operation performed during elimination.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RowOperation<T> {
    /// Swaps row `row1` and row `row2` ($R_1 \leftrightarrow R_2$).
    Swap {
        /// First row index.
        row1: usize,
        /// Second row index.
        row2: usize,
        /// Human-readable explanation.
        description: String,
    },
    /// Multiplies row `row` by scalar `factor` ($R \leftarrow k \cdot R$).
    Scale {
        /// Row index.
        row: usize,
        /// Scaling multiplier $k$.
        factor: T,
        /// Human-readable explanation.
        description: String,
    },
    /// Adds scaled row to target row ($R_{\text{target}} \leftarrow R_{\text{target}} + k \cdot R_{\text{source}}$).
    AddScaledRow {
        /// Target row index.
        target_row: usize,
        /// Source row index.
        source_row: usize,
        /// Factor $k$.
        factor: T,
        /// Human-readable explanation.
        description: String,
    },
}

/// A snapshot of a single step in the elimination process.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EliminationStep<T> {
    /// The elementary row operation performed.
    pub operation: RowOperation<T>,
    /// The matrix state immediately after this operation.
    pub matrix: Matrix<T>,
}

/// Complete history of an elimination run with steps and metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EliminationHistory<T> {
    /// The initial input matrix.
    pub initial: Matrix<T>,
    /// Chronological list of elimination steps.
    pub steps: Vec<EliminationStep<T>>,
    /// Resulting matrix in echelon form.
    pub final_matrix: Matrix<T>,
    /// Identified pivot coordinates as `(row, col)`.
    pub pivots: Vec<(usize, usize)>,
    /// Total number of row swaps (used for determinant sign).
    pub row_swaps: usize,
    /// Multiplier accumulated from row scaling.
    pub det_scale_factor: T,
}

/// Computes Row Echelon Form (REF) using Gaussian elimination with partial pivoting.
pub fn gaussian_elimination<T: Scalar>(
    matrix: &Matrix<T>,
) -> Result<EliminationHistory<T>, LinearAlgebraError> {
    let mut current = matrix.clone();
    let mut steps = Vec::new();
    let mut pivots = Vec::new();
    let mut row_swaps = 0;
    let det_scale_factor = T::one();

    let rows = current.rows();
    let cols = current.cols();
    let mut pivot_row = 0;

    for col in 0..cols {
        if pivot_row >= rows {
            break;
        }

        // Find pivot with largest absolute value
        let mut best_row = pivot_row;
        let mut max_abs = current[(pivot_row, col)].abs_f64();
        for r in (pivot_row + 1)..rows {
            let val_abs = current[(r, col)].abs_f64();
            if val_abs > max_abs {
                max_abs = val_abs;
                best_row = r;
            }
        }

        if current[(best_row, col)].is_zero() {
            continue;
        }

        // Swap rows if necessary
        if best_row != pivot_row {
            current.swap_rows(pivot_row, best_row)?;
            row_swaps += 1;
            let op = RowOperation::Swap {
                row1: pivot_row + 1,
                row2: best_row + 1,
                description: format!("R{} <-> R{}", pivot_row + 1, best_row + 1),
            };
            steps.push(EliminationStep {
                operation: op,
                matrix: current.clone(),
            });
        }

        pivots.push((pivot_row, col));
        let pivot_val = current[(pivot_row, col)].clone();

        // Eliminate below pivot
        for r in (pivot_row + 1)..rows {
            let elem = current[(r, col)].clone();
            if !elem.is_zero() {
                let ratio = elem.div(&pivot_val)?;
                let factor = ratio.neg()?;
                current.add_scaled_row(r, pivot_row, &factor)?;
                let op = RowOperation::AddScaledRow {
                    target_row: r + 1,
                    source_row: pivot_row + 1,
                    factor: factor.clone(),
                    description: format!(
                        "R{} <- R{} + ({}) * R{}",
                        r + 1,
                        r + 1,
                        factor,
                        pivot_row + 1
                    ),
                };
                steps.push(EliminationStep {
                    operation: op,
                    matrix: current.clone(),
                });
            }
        }

        pivot_row += 1;
    }

    Ok(EliminationHistory {
        initial: matrix.clone(),
        steps,
        final_matrix: current,
        pivots,
        row_swaps,
        det_scale_factor,
    })
}

/// Computes Reduced Row Echelon Form (RREF) using Gauss-Jordan elimination.
pub fn gauss_jordan_elimination<T: Scalar>(
    matrix: &Matrix<T>,
) -> Result<EliminationHistory<T>, LinearAlgebraError> {
    let mut history = gaussian_elimination(matrix)?;
    let mut current = history.final_matrix;
    let mut det_scale_factor = history.det_scale_factor;

    // Scale each pivot to 1 and eliminate above
    for &(r, c) in history.pivots.iter().rev() {
        let pivot_val = current[(r, c)].clone();
        if !pivot_val.is_one() {
            let inv_pivot = T::one().div(&pivot_val)?;
            current.scale_row(r, &inv_pivot)?;
            det_scale_factor = det_scale_factor.mul(&pivot_val)?;
            let op = RowOperation::Scale {
                row: r + 1,
                factor: inv_pivot.clone(),
                description: format!("R{} <- ({}) * R{}", r + 1, inv_pivot, r + 1),
            };
            history.steps.push(EliminationStep {
                operation: op,
                matrix: current.clone(),
            });
        }

        // Eliminate entries above pivot
        for i in 0..current.rows() {
            if i != r {
                let elem = current[(i, c)].clone();
                if !elem.is_zero() {
                    let factor = elem.neg()?;
                    current.add_scaled_row(i, r, &factor)?;
                    let op = RowOperation::AddScaledRow {
                        target_row: i + 1,
                        source_row: r + 1,
                        factor: factor.clone(),
                        description: format!(
                            "R{} <- R{} + ({}) * R{}",
                            i + 1,
                            i + 1,
                            factor,
                            r + 1
                        ),
                    };
                    history.steps.push(EliminationStep {
                        operation: op,
                        matrix: current.clone(),
                    });
                }
            }
        }
    }

    history.final_matrix = current;
    history.det_scale_factor = det_scale_factor;
    Ok(history)
}

/// Returns the Row Echelon Form (REF) of a matrix.
pub fn ref_matrix<T: Scalar>(matrix: &Matrix<T>) -> Result<Matrix<T>, LinearAlgebraError> {
    Ok(gaussian_elimination(matrix)?.final_matrix)
}

/// Returns the Reduced Row Echelon Form (RREF) of a matrix.
pub fn rref_matrix<T: Scalar>(matrix: &Matrix<T>) -> Result<Matrix<T>, LinearAlgebraError> {
    Ok(gauss_jordan_elimination(matrix)?.final_matrix)
}

/// Returns the pivot locations `(row, col)` of a matrix.
pub fn find_pivots<T: Scalar>(
    matrix: &Matrix<T>,
) -> Result<Vec<(usize, usize)>, LinearAlgebraError> {
    Ok(gaussian_elimination(matrix)?.pivots)
}
