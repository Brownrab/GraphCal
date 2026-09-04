//! Linear system solving ($Ax = b$), nullspace, column space, and row space.

use serde::{Deserialize, Serialize};

use crate::elimination::gauss_jordan_elimination;
use crate::error::LinearAlgebraError;
use crate::matrix::Matrix;
use crate::scalar::Scalar;
use crate::vector::Vector;

/// The solution structure of a linear system $Ax = b$.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum LinearSystemSolution<T> {
    /// Exactly one unique solution exists.
    Unique(Vector<T>),
    /// Infinitely many solutions exist (particular solution + nullspace basis).
    Infinite {
        /// A particular solution $x_p$.
        particular: Vector<T>,
        /// Basis vectors spanning the homogeneous nullspace $\operatorname{Null}(A)$.
        nullspace_basis: Vec<Vector<T>>,
        /// 0-based column indices of free variables.
        free_variables: Vec<usize>,
    },
    /// No solution exists (system is contradictory).
    Inconsistent,
}

/// Solves the linear system $Ax = b$.
pub fn solve_linear_system<T: Scalar>(
    a: &Matrix<T>,
    b: &Vector<T>,
) -> Result<LinearSystemSolution<T>, LinearAlgebraError> {
    if a.rows() != b.len() {
        return Err(LinearAlgebraError::DimensionMismatch(format!(
            "matrix rows ({}) does not match RHS vector length ({})",
            a.rows(),
            b.len()
        )));
    }

    let n = a.cols();
    let augmented = a.augment_vector(b)?;
    let history = gauss_jordan_elimination(&augmented)?;
    let rref = history.final_matrix;

    // Check for inconsistent row: [0 0 ... 0 | non-zero]
    for &(_r, c) in &history.pivots {
        if c == n {
            return Ok(LinearSystemSolution::Inconsistent);
        }
    }

    // Collect pivot columns
    let mut is_pivot_col = vec![false; n];
    let mut pivot_row_for_col = vec![None; n];
    for &(r, c) in &history.pivots {
        if c < n {
            is_pivot_col[c] = true;
            pivot_row_for_col[c] = Some(r);
        }
    }

    let free_cols: Vec<usize> = (0..n).filter(|&c| !is_pivot_col[c]).collect();

    // Unique solution case
    if free_cols.is_empty() {
        let mut x_data = vec![T::zero(); n];
        for c in 0..n {
            if let Some(r) = pivot_row_for_col[c] {
                x_data[c] = rref[(r, n)].clone();
            }
        }
        return Ok(LinearSystemSolution::Unique(Vector::from_vec_unchecked(
            x_data,
        )));
    }

    // Infinite solutions case: compute particular solution and nullspace basis
    let mut particular_data = vec![T::zero(); n];
    for c in 0..n {
        if let Some(r) = pivot_row_for_col[c] {
            particular_data[c] = rref[(r, n)].clone();
        }
    }
    let particular = Vector::from_vec_unchecked(particular_data);

    let mut nullspace_basis = Vec::with_capacity(free_cols.len());
    for &free_col in &free_cols {
        let mut basis_vec = vec![T::zero(); n];
        basis_vec[free_col] = T::one();
        for c in 0..n {
            if let Some(r) = pivot_row_for_col[c] {
                let entry = &rref[(r, free_col)];
                basis_vec[c] = entry.neg()?;
            }
        }
        nullspace_basis.push(Vector::from_vec_unchecked(basis_vec));
    }

    Ok(LinearSystemSolution::Infinite {
        particular,
        nullspace_basis,
        free_variables: free_cols,
    })
}

/// Computes a basis for the nullspace $\operatorname{Null}(A) = \{x \mid Ax = 0\}$.
pub fn nullspace<T: Scalar>(matrix: &Matrix<T>) -> Result<Vec<Vector<T>>, LinearAlgebraError> {
    let zeros = Vector::zeros(matrix.rows())?;
    match solve_linear_system(matrix, &zeros)? {
        LinearSystemSolution::Unique(_) => Ok(Vec::new()),
        LinearSystemSolution::Infinite {
            nullspace_basis, ..
        } => Ok(nullspace_basis),
        LinearSystemSolution::Inconsistent => unreachable!("homogeneous system is always consistent"),
    }
}

/// Computes a basis for the column space $\operatorname{Col}(A)$ using pivot columns.
pub fn column_space<T: Scalar>(matrix: &Matrix<T>) -> Result<Vec<Vector<T>>, LinearAlgebraError> {
    let history = gauss_jordan_elimination(matrix)?;
    let mut basis = Vec::new();
    for &(_r, c) in &history.pivots {
        basis.push(matrix.col_vec(c)?);
    }
    Ok(basis)
}

/// Computes a basis for the row space $\operatorname{Row}(A)$ from non-zero rows of RREF.
pub fn row_space<T: Scalar>(matrix: &Matrix<T>) -> Result<Vec<Vector<T>>, LinearAlgebraError> {
    let history = gauss_jordan_elimination(matrix)?;
    let rref = history.final_matrix;
    let mut basis = Vec::new();
    for &(r, _c) in &history.pivots {
        basis.push(rref.row_vec(r)?);
    }
    Ok(basis)
}

/// Solves the matrix equation $A X = B$ for matrix $X$.
pub fn solve_matrix_system<T: Scalar>(
    a: &Matrix<T>,
    b: &Matrix<T>,
) -> Result<Matrix<T>, LinearAlgebraError> {
    if a.rows() != b.rows() {
        return Err(LinearAlgebraError::DimensionMismatch(format!(
            "matrix A rows ({}) does not match matrix B rows ({})",
            a.rows(),
            b.rows()
        )));
    }
    let mut x_cols = Vec::with_capacity(b.cols());
    for c in 0..b.cols() {
        let b_col = b.col_vec(c)?;
        match solve_linear_system(a, &b_col)? {
            LinearSystemSolution::Unique(x_col) => x_cols.push(x_col),
            _ => return Err(LinearAlgebraError::SingularMatrix),
        }
    }
    Matrix::from_columns(&x_cols)
}

        nullspace_basis.push(Vector::from_vec_unchecked(basis_vec));
    }

    Ok(LinearSystemSolution::Infinite {
        particular,
        nullspace_basis,
        free_variables: free_cols,
    })
}
