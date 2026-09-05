//! Determinant calculation for square matrices.

use crate::elimination::gaussian_elimination;
use crate::error::LinearAlgebraError;
use crate::matrix::Matrix;
use crate::scalar::Scalar;

/// Computes the determinant of a square matrix.
///
/// Uses direct formulas for $1 \times 1$, $2 \times 2$, and $3 \times 3$ matrices,
/// and $O(n^3)$ Gaussian elimination for larger matrices.
pub fn determinant<T: Scalar>(matrix: &Matrix<T>) -> Result<T, LinearAlgebraError> {
    if !matrix.is_square() {
        return Err(LinearAlgebraError::NonSquareMatrix {
            rows: matrix.rows(),
            cols: matrix.cols(),
        });
    }

    let n = matrix.rows();
    match n {
        1 => Ok(matrix[(0, 0)].clone()),
        2 => {
            let a = &matrix[(0, 0)];
            let b = &matrix[(0, 1)];
            let c = &matrix[(1, 0)];
            let d = &matrix[(1, 1)];
            let ad = a.mul(d)?;
            let bc = b.mul(c)?;
            ad.sub(&bc)
        }
        3 => {
            let a00 = &matrix[(0, 0)];
            let a01 = &matrix[(0, 1)];
            let a02 = &matrix[(0, 2)];
            let a10 = &matrix[(1, 0)];
            let a11 = &matrix[(1, 1)];
            let a12 = &matrix[(1, 2)];
            let a20 = &matrix[(2, 0)];
            let a21 = &matrix[(2, 1)];
            let a22 = &matrix[(2, 2)];

            // term0 = a00 * (a11 * a22 - a12 * a21)
            let m0 = a11.mul(a22)?.sub(&a12.mul(a21)?)?;
            let t0 = a00.mul(&m0)?;

            // term1 = a01 * (a10 * a22 - a12 * a20)
            let m1 = a10.mul(a22)?.sub(&a12.mul(a20)?)?;
            let t1 = a01.mul(&m1)?;

            // term2 = a02 * (a10 * a21 - a11 * a20)
            let m2 = a10.mul(a21)?.sub(&a11.mul(a20)?)?;
            let t2 = a02.mul(&m2)?;

            t0.sub(&t1)?.add(&t2)
        }
        _ => {
            let history = gaussian_elimination(matrix)?;
            if history.pivots.len() < n {
                return Ok(T::zero());
            }
            let mut det = T::one();
            for i in 0..n {
                let diag = &history.final_matrix[(i, i)];
                det = det.mul(diag)?;
            }
            if history.row_swaps % 2 == 1 {
                det = det.neg()?;
            }
            Ok(det)
        }
    }
}
