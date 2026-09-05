//! Eigenvalues, eigenvectors, and spectral algorithms.

use serde::{Deserialize, Serialize};

use crate::error::LinearAlgebraError;
use crate::matrix::Matrix;
use crate::scalar::Scalar;
use crate::vector::Vector;

/// An eigenvalue and its corresponding eigenvector.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EigenPair<T> {
    /// The scalar eigenvalue $\lambda$.
    pub eigenvalue: T,
    /// The corresponding eigenvector $v$ such that $Av = \lambda v$.
    pub eigenvector: Vector<T>,
}

/// Computes all real eigenvalues and eigenvectors for a $2 \times 2$ matrix.
pub fn eigen_2x2<T: Scalar>(
    matrix: &Matrix<T>,
) -> Result<Vec<EigenPair<f64>>, LinearAlgebraError> {
    if matrix.shape() != (2, 2) {
        return Err(LinearAlgebraError::NonSquareMatrix {
            rows: matrix.rows(),
            cols: matrix.cols(),
        });
    }

    let a = matrix[(0, 0)].to_f64();
    let b = matrix[(0, 1)].to_f64();
    let c = matrix[(1, 0)].to_f64();
    let d = matrix[(1, 1)].to_f64();

    let trace = a + d;
    let det = a * d - b * c;
    let disc = trace * trace - 4.0 * det;

    if disc < -1e-12 {
        // Complex conjugate eigenvalues
        return Ok(Vec::new());
    }

    let sqrt_disc = if disc > 0.0 { disc.sqrt() } else { 0.0 };
    let lambda1 = (trace + sqrt_disc) * 0.5;
    let lambda2 = (trace - sqrt_disc) * 0.5;

    let compute_vec = |lambda: f64| -> Result<Vector<f64>, LinearAlgebraError> {
        let m00 = a - lambda;
        let m01 = b;
        let m10 = c;
        let m11 = d - lambda;

        let v = if m01.abs() > 1e-12 {
            Vector::new(vec![-m01, m00])?
        } else if m10.abs() > 1e-12 {
            Vector::new(vec![m11, -m10])?
        } else if m00.abs() > 1e-12 {
            Vector::new(vec![0.0, 1.0])?
        } else {
            Vector::new(vec![1.0, 0.0])?
        };
        v.normalize()
    };

    let mut pairs = Vec::new();
    let v1 = compute_vec(lambda1)?;
    pairs.push(EigenPair {
        eigenvalue: lambda1,
        eigenvector: v1,
    });

    if (lambda1 - lambda2).abs() > 1e-12 {
        let v2 = compute_vec(lambda2)?;
        pairs.push(EigenPair {
            eigenvalue: lambda2,
            eigenvector: v2,
        });
    }

    Ok(pairs)
}

/// Computes the dominant eigenvalue and eigenvector using Power Iteration.
pub fn power_iteration(
    matrix: &Matrix<f64>,
    max_iter: usize,
    tol: f64,
) -> Result<EigenPair<f64>, LinearAlgebraError> {
    if !matrix.is_square() {
        return Err(LinearAlgebraError::NonSquareMatrix {
            rows: matrix.rows(),
            cols: matrix.cols(),
        });
    }
    let n = matrix.rows();
    let mut v = Vector::<f64>::ones(n)?.normalize()?;
    let mut lambda = 0.0;

    for _ in 0..max_iter {
        let next_v = matrix.mul_vector(&v)?;
        let next_lambda = v.dot(&next_v)?;
        let norm = next_v.norm_l2()?;
        if norm <= 1e-14 {
            return Err(LinearAlgebraError::SingularMatrix);
        }
        let normalized_v = next_v.scale(&(1.0 / norm))?;

        if (next_lambda - lambda).abs() < tol {
            return Ok(EigenPair {
                eigenvalue: next_lambda,
                eigenvector: normalized_v,
            });
        }
        lambda = next_lambda;
        v = normalized_v;
    }

    Ok(EigenPair {
        eigenvalue: lambda,
        eigenvector: v,
    })
}
