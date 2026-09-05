//! Matrix inversion via Gauss-Jordan elimination and direct formulas.

use crate::elimination::{EliminationHistory, gauss_jordan_elimination};
use crate::error::LinearAlgebraError;
use crate::matrix::Matrix;
use crate::scalar::Scalar;

/// Computes the inverse of a square matrix $A^{-1}$.
///
/// # Errors
/// - `LinearAlgebraError::NonSquareMatrix` if matrix is not square.
/// - `LinearAlgebraError::SingularMatrix` if determinant is zero.
pub fn inverse<T: Scalar>(matrix: &Matrix<T>) -> Result<Matrix<T>, LinearAlgebraError> {
    Ok(inverse_with_steps(matrix)?.0)
}

/// Computes the inverse of a square matrix and returns the elimination step history.
pub fn inverse_with_steps<T: Scalar>(
    matrix: &Matrix<T>,
) -> Result<(Matrix<T>, EliminationHistory<T>), LinearAlgebraError> {
    if !matrix.is_square() {
        return Err(LinearAlgebraError::NonSquareMatrix {
            rows: matrix.rows(),
            cols: matrix.cols(),
        });
    }

    let n = matrix.rows();

    if n == 1 {
        let val = &matrix[(0, 0)];
        if val.is_zero() {
            return Err(LinearAlgebraError::SingularMatrix);
        }
        let inv_val = T::one().div(val)?;
        let inv_mat = Matrix::new(1, 1, vec![inv_val])?;
        let history = gauss_jordan_elimination(matrix)?;
        return Ok((inv_mat, history));
    }

    if n == 2 {
        let a = &matrix[(0, 0)];
        let b = &matrix[(0, 1)];
        let c = &matrix[(1, 0)];
        let d = &matrix[(1, 1)];

        let ad = a.mul(d)?;
        let bc = b.mul(c)?;
        let det = ad.sub(&bc)?;

        if det.is_zero() {
            return Err(LinearAlgebraError::SingularMatrix);
        }

        let inv_det = T::one().div(&det)?;
        let inv00 = d.mul(&inv_det)?;
        let inv01 = b.neg()?.mul(&inv_det)?;
        let inv10 = c.neg()?.mul(&inv_det)?;
        let inv11 = a.mul(&inv_det)?;

        let inv_mat = Matrix::new(2, 2, vec![inv00, inv01, inv10, inv11])?;
        let history = gauss_jordan_elimination(matrix)?;
        return Ok((inv_mat, history));
    }

    // Augment with identity: [A | I_n]
    let identity = Matrix::identity(n)?;
    let augmented = matrix.augment(&identity)?;
    let history = gauss_jordan_elimination(&augmented)?;

    // Verify all n pivots were found in the left half
    let left_pivots = history
        .pivots
        .iter()
        .filter(|&&(r, c)| r < n && c < n && r == c)
        .count();

    if left_pivots < n {
        return Err(LinearAlgebraError::SingularMatrix);
    }

    // Extract right n x n submatrix
    let inv_mat = history.final_matrix.submatrix(0, n, n, n)?;
    Ok((inv_mat, history))
}
