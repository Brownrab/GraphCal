//! Dense 2-dimensional matrix type and core matrix manipulation.

use std::fmt;
use std::ops::{Index, IndexMut};

use serde::{Deserialize, Serialize};

use crate::error::LinearAlgebraError;
use crate::scalar::Scalar;
use crate::vector::Vector;

/// A dense 2-dimensional matrix with row-major storage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Matrix<T> {
    pub(crate) rows: usize,
    pub(crate) cols: usize,
    pub(crate) data: Vec<T>,
}

impl<T> Matrix<T> {
    /// Creates a matrix of size `rows x cols` from flat row-major data.
    ///
    /// # Errors
    /// Returns an error if `rows == 0`, `cols == 0`, or `data.len() != rows * cols`.
    pub fn new(rows: usize, cols: usize, data: Vec<T>) -> Result<Self, LinearAlgebraError> {
        if rows == 0 || cols == 0 {
            return Err(LinearAlgebraError::Empty(
                "matrix dimensions must be non-zero".to_owned(),
            ));
        }
        if data.len() != rows * cols {
            return Err(LinearAlgebraError::DimensionMismatch(format!(
                "expected {} elements for {}x{} matrix, got {}",
                rows * cols,
                rows,
                cols,
                data.len()
            )));
        }
        Ok(Self { rows, cols, data })
    }

    /// Creates a matrix without dimension checking (for internal algorithms).
    #[must_use]
    pub fn from_vec_unchecked(rows: usize, cols: usize, data: Vec<T>) -> Self {
        Self { rows, cols, data }
    }

    /// Creates a matrix from a 2D slice of rows.
    pub fn from_2d(grid: &[Vec<T>]) -> Result<Self, LinearAlgebraError>
    where
        T: Clone,
    {
        if grid.is_empty() {
            return Err(LinearAlgebraError::Empty("empty row list".to_owned()));
        }
        let rows = grid.len();
        let cols = grid[0].len();
        if cols == 0 {
            return Err(LinearAlgebraError::Empty("rows cannot be empty".to_owned()));
        }
        let mut data = Vec::with_capacity(rows * cols);
        for (i, row) in grid.iter().enumerate() {
            if row.len() != cols {
                return Err(LinearAlgebraError::DimensionMismatch(format!(
                    "row {i} has {} columns, expected {cols}",
                    row.len()
                )));
            }
            data.extend_from_slice(row);
        }
        Ok(Self { rows, cols, data })
    }

    /// Creates a matrix from a function `f(row, col) -> T`.
    pub fn from_fn(
        rows: usize,
        cols: usize,
        mut f: impl FnMut(usize, usize) -> T,
    ) -> Result<Self, LinearAlgebraError> {
        if rows == 0 || cols == 0 {
            return Err(LinearAlgebraError::Empty(
                "matrix dimensions must be non-zero".to_owned(),
            ));
        }
        let mut data = Vec::with_capacity(rows * cols);
        for r in 0..rows {
            for c in 0..cols {
                data.push(f(r, c));
            }
        }
        Ok(Self { rows, cols, data })
    }

    /// Number of rows.
    #[must_use]
    pub fn rows(&self) -> usize {
        self.rows
    }

    /// Number of columns.
    #[must_use]
    pub fn cols(&self) -> usize {
        self.cols
    }

    /// Shape as `(rows, cols)`.
    #[must_use]
    pub fn shape(&self) -> (usize, usize) {
        (self.rows, self.cols)
    }

    /// Total number of elements (`rows * cols`).
    #[must_use]
    pub fn len(&self) -> usize {
        self.data.len()
    }

    /// Returns `true` if matrix contains no elements.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Returns `true` if matrix is square (`rows == cols`).
    #[must_use]
    pub fn is_square(&self) -> bool {
        self.rows == self.cols
    }

    /// Returns a slice of the raw row-major storage.
    #[must_use]
    pub fn as_slice(&self) -> &[T] {
        &self.data
    }

    /// Returns a mutable slice of the raw row-major storage.
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        &mut self.data
    }

    /// Consumes the matrix and returns the underlying `Vec<T>`.
    #[must_use]
    pub fn into_vec(self) -> Vec<T> {
        self.data
    }
    /// Returns element at `(row, col)`.
    #[must_use]
    pub fn get(&self, row: usize, col: usize) -> Option<&T> {
        if row < self.rows && col < self.cols {
            Some(&self.data[row * self.cols + col])
        } else {
            None
        }
    }

    /// Returns mutable element at `(row, col)`.
    pub fn get_mut(&mut self, row: usize, col: usize) -> Option<&mut T> {
        if row < self.rows && col < self.cols {
            Some(&mut self.data[row * self.cols + col])
        } else {
            None
        }
    }

    /// Sets element at `(row, col)`.
    pub fn set(&mut self, row: usize, col: usize, value: T) -> Result<(), LinearAlgebraError> {
        if row < self.rows && col < self.cols {
            self.data[row * self.cols + col] = value;
            Ok(())
        } else {
            Err(LinearAlgebraError::IndexOutOfBounds {
                row,
                col,
                rows: self.rows,
                cols: self.cols,
            })
        }
    }

    /// Returns a slice for row `r`.
    pub fn row_slice(&self, r: usize) -> Result<&[T], LinearAlgebraError> {
        if r >= self.rows {
            return Err(LinearAlgebraError::IndexOutOfBounds {
                row: r,
                col: 0,
                rows: self.rows,
                cols: self.cols,
            });
        }
        let start = r * self.cols;
        Ok(&self.data[start..start + self.cols])
    }

    /// Extracts row `r` as a [`Vector<T>`].
    pub fn row_vec(&self, r: usize) -> Result<Vector<T>, LinearAlgebraError>
    where
        T: Clone,
    {
        Ok(Vector::from_vec_unchecked(self.row_slice(r)?.to_vec()))
    }

    /// Extracts column `c` as a [`Vector<T>`].
    pub fn col_vec(&self, c: usize) -> Result<Vector<T>, LinearAlgebraError>
    where
        T: Clone,
    {
        if c >= self.cols {
            return Err(LinearAlgebraError::IndexOutOfBounds {
                row: 0,
                col: c,
                rows: self.rows,
                cols: self.cols,
            });
        }
        let mut col_data = Vec::with_capacity(self.rows);
        for r in 0..self.rows {
            col_data.push(self.data[r * self.cols + c].clone());
        }
        Ok(Vector::from_vec_unchecked(col_data))
    }

    /// Computes the transpose of the matrix.
    #[must_use]
    pub fn transpose(&self) -> Self
    where
        T: Clone,
    {
        let mut transposed = Vec::with_capacity(self.rows * self.cols);
        for c in 0..self.cols {
            for r in 0..self.rows {
                transposed.push(self.data[r * self.cols + c].clone());
            }
        }
        Self {
            rows: self.cols,
            cols: self.rows,
            data: transposed,
        }
    }

    /// Swaps row `r1` and row `r2` in place.
    pub fn swap_rows(&mut self, r1: usize, r2: usize) -> Result<(), LinearAlgebraError> {
        if r1 >= self.rows || r2 >= self.rows {
            return Err(LinearAlgebraError::IndexOutOfBounds {
                row: r1.max(r2),
                col: 0,
                rows: self.rows,
                cols: self.cols,
            });
        }
        if r1 == r2 {
            return Ok(());
        }
        let cols = self.cols;
        for c in 0..cols {
            self.data.swap(r1 * cols + c, r2 * cols + c);
        }
        Ok(())
    }

    /// Swaps column `c1` and column `c2` in place.
    pub fn swap_cols(&mut self, c1: usize, c2: usize) -> Result<(), LinearAlgebraError> {
        if c1 >= self.cols || c2 >= self.cols {
            return Err(LinearAlgebraError::IndexOutOfBounds {
                row: 0,
                col: c1.max(c2),
                rows: self.rows,
                cols: self.cols,
            });
        }
        if c1 == c2 {
            return Ok(());
        }
        let cols = self.cols;
        for r in 0..self.rows {
            self.data.swap(r * cols + c1, r * cols + c2);
        }
        Ok(())
    }
}

impl<T: Scalar> Matrix<T> {
    /// Creates a zero matrix of size `rows x cols`.
    pub fn zeros(rows: usize, cols: usize) -> Result<Self, LinearAlgebraError> {
        if rows == 0 || cols == 0 {
            return Err(LinearAlgebraError::Empty(
                "matrix dimensions must be non-zero".to_owned(),
            ));
        }
        Ok(Self {
            rows,
            cols,
            data: vec![T::zero(); rows * cols],
        })
    }

    /// Creates a matrix filled with ones of size `rows x cols`.
    pub fn ones(rows: usize, cols: usize) -> Result<Self, LinearAlgebraError> {
        if rows == 0 || cols == 0 {
            return Err(LinearAlgebraError::Empty(
                "matrix dimensions must be non-zero".to_owned(),
            ));
        }
        Ok(Self {
            rows,
            cols,
            data: vec![T::one(); rows * cols],
        })
    }

    /// Creates an `n x n` identity matrix $I_n$.
    pub fn identity(n: usize) -> Result<Self, LinearAlgebraError> {
        if n == 0 {
            return Err(LinearAlgebraError::Empty(
                "identity matrix size must be >= 1".to_owned(),
            ));
        }
        let mut mat = Self::zeros(n, n)?;
        for i in 0..n {
            mat.data[i * n + i] = T::one();
        }
        Ok(mat)
    }

    /// Creates a diagonal matrix with the given diagonal elements.
    pub fn diagonal(diag: &[T]) -> Result<Self, LinearAlgebraError> {
        let n = diag.len();
        if n == 0 {
            return Err(LinearAlgebraError::Empty(
                "diagonal must have at least 1 element".to_owned(),
            ));
        }
        let mut mat = Self::zeros(n, n)?;
        for (i, val) in diag.iter().enumerate() {
            mat.data[i * n + i] = val.clone();
        }
        Ok(mat)
    }

    /// Creates a matrix from a slice of column vectors.
    pub fn from_columns(columns: &[Vector<T>]) -> Result<Self, LinearAlgebraError> {
        if columns.is_empty() {
            return Err(LinearAlgebraError::Empty(
                "cannot construct matrix from empty columns".to_owned(),
            ));
        }
        let rows = columns[0].len();
        let cols = columns.len();
        let mut data = Vec::with_capacity(rows * cols);
        for r in 0..rows {
            for col in columns {
                if col.len() != rows {
                    return Err(LinearAlgebraError::DimensionMismatch(format!(
                        "column length mismatch: expected {rows}, got {}",
                        col.len()
                    )));
                }
                data.push(col[r].clone());
            }
        }
        Ok(Self { rows, cols, data })
    }

    /// Creates a matrix from a slice of row vectors.
    pub fn from_rows(row_vectors: &[Vector<T>]) -> Result<Self, LinearAlgebraError> {
        if row_vectors.is_empty() {
            return Err(LinearAlgebraError::Empty(
                "cannot construct matrix from empty rows".to_owned(),
            ));
        }
        let rows = row_vectors.len();
        let cols = row_vectors[0].len();
        let mut data = Vec::with_capacity(rows * cols);
        for row in row_vectors {
            if row.len() != cols {
                return Err(LinearAlgebraError::DimensionMismatch(format!(
                    "row length mismatch: expected {cols}, got {}",
                    row.len()
                )));
            }
            data.extend_from_slice(row.as_slice());
        }
        Ok(Self { rows, cols, data })
    }
    /// Multiplies row `r` by `factor` in place: $R_r \leftarrow \text{factor} \cdot R_r$.
    pub fn scale_row(&mut self, r: usize, factor: &T) -> Result<(), LinearAlgebraError> {
        if r >= self.rows {
            return Err(LinearAlgebraError::IndexOutOfBounds {
                row: r,
                col: 0,
                rows: self.rows,
                cols: self.cols,
            });
        }
        let start = r * self.cols;
        for c in 0..self.cols {
            self.data[start + c] = self.data[start + c].mul(factor)?;
        }
        Ok(())
    }

    /// Adds scaled row to target row in place: $R_{\text{target}} \leftarrow R_{\text{target}} + \text{factor} \cdot R_{\text{source}}$.
    pub fn add_scaled_row(
        &mut self,
        target_r: usize,
        source_r: usize,
        factor: &T,
    ) -> Result<(), LinearAlgebraError> {
        if target_r >= self.rows || source_r >= self.rows {
            return Err(LinearAlgebraError::IndexOutOfBounds {
                row: target_r.max(source_r),
                col: 0,
                rows: self.rows,
                cols: self.cols,
            });
        }
        let cols = self.cols;
        for c in 0..cols {
            let src_val = self.data[source_r * cols + c].clone();
            let scaled = src_val.mul(factor)?;
            let current = self.data[target_r * cols + c].clone();
            self.data[target_r * cols + c] = current.add(&scaled)?;
        }
        Ok(())
    }

    /// Computes the trace ($\sum A_{ii}$) of a square matrix.
    pub fn trace(&self) -> Result<T, LinearAlgebraError> {
        if !self.is_square() {
            return Err(LinearAlgebraError::NonSquareMatrix {
                rows: self.rows,
                cols: self.cols,
            });
        }
        let mut sum = T::zero();
        for i in 0..self.rows {
            sum = sum.add(&self.data[i * self.cols + i])?;
        }
        Ok(sum)
    }

    /// Checks whether matrix is symmetric: $A = A^T$.
    #[must_use]
    pub fn is_symmetric(&self) -> bool {
        if !self.is_square() {
            return false;
        }
        for r in 0..self.rows {
            for c in (r + 1)..self.cols {
                if self.data[r * self.cols + c] != self.data[c * self.cols + r] {
                    return false;
                }
            }
        }
        true
    }

    /// Checks whether all non-diagonal elements are zero.
    #[must_use]
    pub fn is_diagonal(&self) -> bool {
        if !self.is_square() {
            return false;
        }
        for r in 0..self.rows {
            for c in 0..self.cols {
                if r != c && !self.data[r * self.cols + c].is_zero() {
                    return false;
                }
            }
        }
        true
    }

    /// Checks whether all elements below the main diagonal are zero.
    #[must_use]
    pub fn is_upper_triangular(&self) -> bool {
        if !self.is_square() {
            return false;
        }
        for r in 0..self.rows {
            for c in 0..r {
                if !self.data[r * self.cols + c].is_zero() {
                    return false;
                }
            }
        }
        true
    }

    /// Checks whether all elements above the main diagonal are zero.
    #[must_use]
    pub fn is_lower_triangular(&self) -> bool {
        if !self.is_square() {
            return false;
        }
        for r in 0..self.rows {
            for c in (r + 1)..self.cols {
                if !self.data[r * self.cols + c].is_zero() {
                    return false;
                }
            }
        }
        true
    }
    /// Augments another matrix to the right: $[A \mid B]$.
    pub fn augment(&self, right: &Matrix<T>) -> Result<Matrix<T>, LinearAlgebraError> {
        if self.rows != right.rows {
            return Err(LinearAlgebraError::DimensionMismatch(format!(
                "cannot augment matrices with different row counts: {} and {}",
                self.rows, right.rows
            )));
        }
        let new_cols = self.cols + right.cols;
        let mut data = Vec::with_capacity(self.rows * new_cols);
        for r in 0..self.rows {
            data.extend_from_slice(&self.data[r * self.cols..(r + 1) * self.cols]);
            data.extend_from_slice(&right.data[r * right.cols..(r + 1) * right.cols]);
        }
        Ok(Matrix {
            rows: self.rows,
            cols: new_cols,
            data,
        })
    }

    /// Augments a column vector to the right: $[A \mid b]$.
    pub fn augment_vector(&self, vector: &Vector<T>) -> Result<Matrix<T>, LinearAlgebraError> {
        if self.rows != vector.len() {
            return Err(LinearAlgebraError::DimensionMismatch(format!(
                "cannot augment matrix of {} rows with vector of length {}",
                self.rows,
                vector.len()
            )));
        }
        let col_mat = vector.to_column_matrix();
        self.augment(&col_mat)
    }

    /// Stacks another matrix below: $\begin{bmatrix} A \\ B \end{bmatrix}$.
    pub fn stack(&self, bottom: &Matrix<T>) -> Result<Matrix<T>, LinearAlgebraError> {
        if self.cols != bottom.cols {
            return Err(LinearAlgebraError::DimensionMismatch(format!(
                "cannot stack matrices with different column counts: {} and {}",
                self.cols, bottom.cols
            )));
        }
        let mut data = self.data.clone();
        data.extend_from_slice(&bottom.data);
        Ok(Matrix {
            rows: self.rows + bottom.rows,
            cols: self.cols,
            data,
        })
    }

    /// Extracts a submatrix starting at `(start_row, start_col)` with dimensions `num_rows x num_cols`.
    pub fn submatrix(
        &self,
        start_row: usize,
        start_col: usize,
        num_rows: usize,
        num_cols: usize,
    ) -> Result<Matrix<T>, LinearAlgebraError> {
        if num_rows == 0 || num_cols == 0 {
            return Err(LinearAlgebraError::Empty(
                "submatrix dimensions must be non-zero".to_owned(),
            ));
        }
        if start_row + num_rows > self.rows || start_col + num_cols > self.cols {
            return Err(LinearAlgebraError::IndexOutOfBounds {
                row: start_row + num_rows,
                col: start_col + num_cols,
                rows: self.rows,
                cols: self.cols,
            });
        }
        let mut data = Vec::with_capacity(num_rows * num_cols);
        for r in start_row..start_row + num_rows {
            let row_start = r * self.cols + start_col;
            data.extend_from_slice(&self.data[row_start..row_start + num_cols]);
        }
        Ok(Matrix {
            rows: num_rows,
            cols: num_cols,
            data,
        })
    }

    /// Computes the $(i, j)$ minor matrix by deleting row `drop_row` and column `drop_col`.
    pub fn minor(&self, drop_row: usize, drop_col: usize) -> Result<Matrix<T>, LinearAlgebraError> {
        if self.rows <= 1 || self.cols <= 1 {
            return Err(LinearAlgebraError::InvalidOperation(
                "cannot compute minor of a 1x1 or 1-dimensional matrix".to_owned(),
            ));
        }
        if drop_row >= self.rows || drop_col >= self.cols {
            return Err(LinearAlgebraError::IndexOutOfBounds {
                row: drop_row,
                col: drop_col,
                rows: self.rows,
                cols: self.cols,
            });
        }
        let mut data = Vec::with_capacity((self.rows - 1) * (self.cols - 1));
        for r in 0..self.rows {
            if r == drop_row {
                continue;
            }
            for c in 0..self.cols {
                if c == drop_col {
                    continue;
                }
                data.push(self.data[r * self.cols + c].clone());
            }
        }
        Ok(Matrix {
            rows: self.rows - 1,
            cols: self.cols - 1,
            data,
        })
    }
    /// Adds two matrices element-wise: $A + B$.
    pub fn add(&self, other: &Self) -> Result<Self, LinearAlgebraError> {
        if self.shape() != other.shape() {
            return Err(LinearAlgebraError::DimensionMismatch(format!(
                "cannot add matrices of shapes {:?} and {:?}",
                self.shape(),
                other.shape()
            )));
        }
        let mut data = Vec::with_capacity(self.data.len());
        for (a, b) in self.data.iter().zip(other.data.iter()) {
            data.push(a.add(b)?);
        }
        Ok(Self {
            rows: self.rows,
            cols: self.cols,
            data,
        })
    }

    /// Subtracts two matrices element-wise: $A - B$.
    pub fn sub(&self, other: &Self) -> Result<Self, LinearAlgebraError> {
        if self.shape() != other.shape() {
            return Err(LinearAlgebraError::DimensionMismatch(format!(
                "cannot subtract matrices of shapes {:?} and {:?}",
                self.shape(),
                other.shape()
            )));
        }
        let mut data = Vec::with_capacity(self.data.len());
        for (a, b) in self.data.iter().zip(other.data.iter()) {
            data.push(a.sub(b)?);
        }
        Ok(Self {
            rows: self.rows,
            cols: self.cols,
            data,
        })
    }

    /// Matrix multiplication: $C = A \cdot B$.
    pub fn mul(&self, other: &Self) -> Result<Self, LinearAlgebraError> {
        if self.cols != other.rows {
            return Err(LinearAlgebraError::DimensionMismatch(format!(
                "cannot multiply matrices of shapes {:?} and {:?}",
                self.shape(),
                other.shape()
            )));
        }
        let m = self.rows;
        let k = self.cols;
        let n = other.cols;
        let mut data = Vec::with_capacity(m * n);

        for r in 0..m {
            for c in 0..n {
                let mut sum = T::zero();
                for i in 0..k {
                    let a = &self.data[r * k + i];
                    let b = &other.data[i * n + c];
                    let prod = a.mul(b)?;
                    sum = sum.add(&prod)?;
                }
                data.push(sum);
            }
        }

        Ok(Self {
            rows: m,
            cols: n,
            data,
        })
    }

    /// Multiplies matrix by vector: $y = A \cdot x$.
    pub fn mul_vector(&self, vector: &Vector<T>) -> Result<Vector<T>, LinearAlgebraError> {
        if self.cols != vector.len() {
            return Err(LinearAlgebraError::DimensionMismatch(format!(
                "cannot multiply matrix with {} columns by vector of length {}",
                self.cols,
                vector.len()
            )));
        }
        let mut result = Vec::with_capacity(self.rows);
        for r in 0..self.rows {
            let row_slice = self.row_slice(r)?;
            let mut sum = T::zero();
            for (a, x) in row_slice.iter().zip(vector.as_slice().iter()) {
                let prod = a.mul(x)?;
                sum = sum.add(&prod)?;
            }
            result.push(sum);
        }
        Ok(Vector::from_vec_unchecked(result))
    }

    /// Scales matrix by a scalar: $k \cdot A$.
    pub fn scale(&self, factor: &T) -> Result<Self, LinearAlgebraError> {
        let mut data = Vec::with_capacity(self.data.len());
        for a in &self.data {
            data.push(a.mul(factor)?);
        }
        Ok(Self {
            rows: self.rows,
            cols: self.cols,
            data,
        })
    }

    /// Negates matrix element-wise: $-A$.
    pub fn neg(&self) -> Result<Self, LinearAlgebraError> {
        let mut data = Vec::with_capacity(self.data.len());
        for a in &self.data {
            data.push(a.neg()?);
        }
        Ok(Self {
            rows: self.rows,
            cols: self.cols,
            data,
        })
    }
    /// Computes matrix power: $A^p$ for integer exponent $p \ge 0$.
    pub fn pow(&self, exponent: usize) -> Result<Self, LinearAlgebraError> {
        if !self.is_square() {
            return Err(LinearAlgebraError::NonSquareMatrix {
                rows: self.rows,
                cols: self.cols,
            });
        }
        if exponent == 0 {
            return Self::identity(self.rows);
        }
        let mut result = Self::identity(self.rows)?;
        let mut base = self.clone();
        let mut exp = exponent;

        while exp > 0 {
            if exp % 2 == 1 {
                result = result.mul(&base)?;
            }
            if exp > 1 {
                base = base.mul(&base)?;
            }
            exp /= 2;
        }

        Ok(result)
    }

    /// Maps a function over all elements of the matrix.
    pub fn map<U>(&self, mut f: impl FnMut(&T) -> U) -> Matrix<U> {
        Matrix {
            rows: self.rows,
            cols: self.cols,
            data: self.data.iter().map(&mut f).collect(),
        }
    }

    /// Fallibly maps a function over all elements of the matrix.
    pub fn try_map<U>(
        &self,
        mut f: impl FnMut(&T) -> Result<U, LinearAlgebraError>,
    ) -> Result<Matrix<U>, LinearAlgebraError> {
        let mut data = Vec::with_capacity(self.data.len());
        for item in &self.data {
            data.push(f(item)?);
        }
        Ok(Matrix {
            rows: self.rows,
            cols: self.cols,
            data,
        })
    }
}

impl<T> Index<(usize, usize)> for Matrix<T> {
    type Output = T;
    fn index(&self, (row, col): (usize, usize)) -> &Self::Output {
        &self.data[row * self.cols + col]
    }
}

impl<T> IndexMut<(usize, usize)> for Matrix<T> {
    fn index_mut(&mut self, (row, col): (usize, usize)) -> &mut Self::Output {
        &mut self.data[row * self.cols + col]
    }
}

impl<T: fmt::Display> fmt::Display for Matrix<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "[")?;
        for r in 0..self.rows {
            write!(f, "  [")?;
            for c in 0..self.cols {
                if c > 0 {
                    write!(f, ", ")?;
                }
                write!(f, "{}", self.data[r * self.cols + c])?;
            }
            writeln!(f, "]")?;
        }
        write!(f, "]")
    }
}
