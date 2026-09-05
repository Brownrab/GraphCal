//! Matrix rank and nullity computations.

use crate::elimination::gaussian_elimination;
use crate::error::LinearAlgebraError;
use crate::matrix::Matrix;
use crate::scalar::Scalar;

/// Computes the rank of a matrix (the number of linearly independent rows or columns).
pub fn rank<T: Scalar>(matrix: &Matrix<T>) -> Result<usize, LinearAlgebraError> {
    let history = gaussian_elimination(matrix)?;
    Ok(history.pivots.len())
}

/// Computes the nullity of a matrix ($\operatorname{dim}(\operatorname{Null}(A)) = \text{cols} - \text{rank}$).
pub fn nullity<T: Scalar>(matrix: &Matrix<T>) -> Result<usize, LinearAlgebraError> {
    let r = rank(matrix)?;
    Ok(matrix.cols() - r)
}
