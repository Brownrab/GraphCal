//! Linear algebra errors and diagnostic reporting.

use graphcalc_numerics::NumericError;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Errors arising during linear algebra computations.
#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize, Deserialize)]
pub enum LinearAlgebraError {
    /// Dimension mismatch between matrix/vector operands.
    #[error("matrix dimension mismatch: {0}")]
    DimensionMismatch(String),

    /// Expected a square matrix (rows == cols).
    #[error("expected square matrix of size {rows}x{cols}")]
    NonSquareMatrix {
        /// Number of rows.
        rows: usize,
        /// Number of columns.
        cols: usize,
    },

    /// Matrix is singular and cannot be inverted.
    #[error("matrix is singular and has no inverse")]
    SingularMatrix,

    /// Linear system has no solution.
    #[error("linear system is inconsistent and has no solution")]
    InconsistentSystem,

    /// Index out of matrix or vector bounds.
    #[error("index out of bounds: row {row}, col {col} for matrix of size {rows}x{cols}")]
    IndexOutOfBounds {
        /// Attempted row index.
        row: usize,
        /// Attempted col index.
        col: usize,
        /// Total matrix rows.
        rows: usize,
        /// Total matrix columns.
        cols: usize,
    },

    /// Empty matrix or vector.
    #[error("empty matrix or vector: {0}")]
    Empty(String),

    /// Underlying numeric error (e.g. division by zero or non-finite float).
    #[error("numeric error: {0}")]
    Numeric(String),

    /// Invalid operation on matrix or vector.
    #[error("invalid operation: {0}")]
    InvalidOperation(String),

    /// Matrix is not symmetric positive-definite (for Cholesky decomposition).
    #[error("matrix is not symmetric positive-definite")]
    NotPositiveDefinite,
}

impl From<NumericError> for LinearAlgebraError {
    fn from(err: NumericError) -> Self {
        Self::Numeric(err.to_string())
    }
}
