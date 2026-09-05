//! Matrix decompositions: LU ($PA = LU$), QR ($A = QR$), and Cholesky ($A = LL^T$).

use serde::{Deserialize, Serialize};

use crate::error::LinearAlgebraError;
use crate::matrix::Matrix;
use crate::scalar::Scalar;
use crate::vector::Vector;

/// LU decomposition with partial pivoting ($PA = LU$).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LUDecomposition<T> {
    /// Lower triangular matrix with unit diagonal.
    pub l: Matrix<T>,
    /// Upper triangular matrix.
    pub u: Matrix<T>,
    /// Permutation vector representing row interchanges.
    pub p: Vec<usize>,
    /// Number of row permutations.
    pub num_swaps: usize,
}

impl<T: Scalar> LUDecomposition<T> {
    /// Computes the PLU decomposition of a square matrix.
    pub fn decompose(matrix: &Matrix<T>) -> Result<Self, LinearAlgebraError> {
        if !matrix.is_square() {
            return Err(LinearAlgebraError::NonSquareMatrix {
                rows: matrix.rows(),
                cols: matrix.cols(),
            });
        }
        let n = matrix.rows();
        let mut a = matrix.clone();
        let mut p: Vec<usize> = (0..n).collect();
        let mut num_swaps = 0;

        for k in 0..n {
            // Find pivot in column k below/at row k
            let mut max_val = a[(k, k)].abs_f64();
            let mut pivot_row = k;
            for i in (k + 1)..n {
                let val = a[(i, k)].abs_f64();
                if val > max_val {
                    max_val = val;
                    pivot_row = i;
                }
            }

            if a[(pivot_row, k)].is_zero() {
                return Err(LinearAlgebraError::SingularMatrix);
            }

            if pivot_row != k {
                a.swap_rows(k, pivot_row)?;
                p.swap(k, pivot_row);
                num_swaps += 1;
            }

            let pivot = a[(k, k)].clone();
            for i in (k + 1)..n {
                let elem = a[(i, k)].clone();
                let mult = elem.div(&pivot)?;
                a[(i, k)] = mult.clone();

                for j in (k + 1)..n {
                    let top = a[(k, j)].clone();
                    let prod = mult.mul(&top)?;
                    let cur = a[(i, j)].clone();
                    a[(i, j)] = cur.sub(&prod)?;
                }
            }
        }

        // Separate into L and U
        let mut l = Matrix::identity(n)?;
        let mut u = Matrix::zeros(n, n)?;

        for i in 0..n {
            for j in 0..n {
                if i > j {
                    l[(i, j)] = a[(i, j)].clone();
                } else {
                    u[(i, j)] = a[(i, j)].clone();
                }
            }
        }

        Ok(Self {
            l,
            u,
            p,
            num_swaps,
        })
    }

    /// Solves $Ax = b$ using forward and back substitution.
    pub fn solve(&self, b: &Vector<T>) -> Result<Vector<T>, LinearAlgebraError> {
        let n = self.l.rows();
        if b.len() != n {
            return Err(LinearAlgebraError::DimensionMismatch(format!(
                "expected vector of length {n}, got {}",
                b.len()
            )));
        }

        // Apply permutation: Pb
        let mut pb = vec![T::zero(); n];
        for i in 0..n {
            pb[i] = b[self.p[i]].clone();
        }

        // Forward substitution: L y = P b
        let mut y = vec![T::zero(); n];
        for i in 0..n {
            let mut sum = pb[i].clone();
            for j in 0..i {
                let prod = self.l[(i, j)].mul(&y[j])?;
                sum = sum.sub(&prod)?;
            }
            y[i] = sum;
        }

        // Back substitution: U x = y
        let mut x = vec![T::zero(); n];
        for i in (0..n).rev() {
            let mut sum = y[i].clone();
            for j in (i + 1)..n {
                let prod = self.u[(i, j)].mul(&x[j])?;
                sum = sum.sub(&prod)?;
            }
            let u_ii = &self.u[(i, i)];
            if u_ii.is_zero() {
                return Err(LinearAlgebraError::SingularMatrix);
            }
            x[i] = sum.div(u_ii)?;
        }

        Ok(Vector::from_vec_unchecked(x))
    }

    /// Computes the determinant from $U$ and row permutations.
    pub fn determinant(&self) -> Result<T, LinearAlgebraError> {
        let n = self.u.rows();
        let mut det = T::one();
        for i in 0..n {
            det = det.mul(&self.u[(i, i)])?;
        }
        if self.num_swaps % 2 == 1 {
            det = det.neg()?;
        }
        Ok(det)
    }
}

/// QR decomposition ($A = QR$) where $Q$ has orthonormal columns and $R$ is upper-triangular.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QRDecomposition {
    /// Matrix $Q$ with orthonormal columns ($Q^T Q = I$).
    pub q: Matrix<f64>,
    /// Upper triangular matrix $R$.
    pub r: Matrix<f64>,
}

impl QRDecomposition {
    /// Computes the QR decomposition of an $m \times n$ matrix ($m \ge n$) via Modified Gram-Schmidt.
    pub fn decompose<T: Scalar>(matrix: &Matrix<T>) -> Result<Self, LinearAlgebraError> {
        let m = matrix.rows();
        let n = matrix.cols();
        if m < n {
            return Err(LinearAlgebraError::InvalidOperation(format!(
                "QR decomposition requires rows >= cols, got {m}x{n}"
            )));
        }

        // Convert input matrix to f64
        let float_mat = matrix.map(|x| x.to_f64());
        let mut q_cols: Vec<Vector<f64>> = Vec::with_capacity(n);
        let mut r = Matrix::zeros(n, n)?;

        for j in 0..n {
            let mut v = float_mat.col_vec(j)?;
            for i in 0..j {
                let r_ij = q_cols[i].dot(&v)?;
                r[(i, j)] = r_ij;
                let scaled_qi = q_cols[i].scale(&r_ij)?;
                v = v.sub(&scaled_qi)?;
            }
            let r_jj = v.norm_l2()?;
            if r_jj <= 1e-14 {
                return Err(LinearAlgebraError::SingularMatrix);
            }
            r[(j, j)] = r_jj;
            let q_j = v.scale(&(1.0 / r_jj))?;
            q_cols.push(q_j);
        }

        let q = Matrix::from_columns(&q_cols)?;
        Ok(Self { q, r })
    }

    /// Solves the linear system / least-squares problem $A x = b$ via $R x = Q^T b$.
    pub fn solve(&self, b: &Vector<f64>) -> Result<Vector<f64>, LinearAlgebraError> {
        let qt = self.q.transpose();
        let qtb = qt.mul_vector(b)?;
        let n = self.r.rows();

        let mut x = vec![0.0; n];
        for i in (0..n).rev() {
            let mut sum = qtb[i];
            for j in (i + 1)..n {
                sum -= self.r[(i, j)] * x[j];
            }
            let r_ii = self.r[(i, i)];
            if r_ii.abs() <= 1e-14 {
                return Err(LinearAlgebraError::SingularMatrix);
            }
            x[i] = sum / r_ii;
        }
        Ok(Vector::from_vec_unchecked(x))
    }
}

/// Cholesky decomposition ($A = LL^T$) for symmetric positive-definite matrices.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CholeskyDecomposition {
    /// Lower triangular matrix $L$.
    pub l: Matrix<f64>,
}

impl CholeskyDecomposition {
    /// Computes the Cholesky factor $L$ of a symmetric positive-definite matrix.
    pub fn decompose<T: Scalar>(matrix: &Matrix<T>) -> Result<Self, LinearAlgebraError> {
        if !matrix.is_square() {
            return Err(LinearAlgebraError::NonSquareMatrix {
                rows: matrix.rows(),
                cols: matrix.cols(),
            });
        }
        let n = matrix.rows();
        let a = matrix.map(|x| x.to_f64());
        let mut l = Matrix::zeros(n, n)?;

        for j in 0..n {
            let mut diag_sum = 0.0;
            for k in 0..j {
                let ljk = l[(j, k)];
                diag_sum += ljk * ljk;
            }
            let diag_val = a[(j, j)] - diag_sum;
            if diag_val <= 0.0 {
                return Err(LinearAlgebraError::NotPositiveDefinite);
            }
            let ljj = diag_val.sqrt();
            l[(j, j)] = ljj;

            for i in (j + 1)..n {
                let mut sum = 0.0;
                for k in 0..j {
                    sum += l[(i, k)] * l[(j, k)];
                }
                l[(i, j)] = (a[(i, j)] - sum) / ljj;
            }
        }

        Ok(Self { l })
    }
}
