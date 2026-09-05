//! Dense 1-dimensional vector type and operations.

use std::fmt;
use std::ops::{Index, IndexMut};

use serde::{Deserialize, Serialize};

use crate::error::LinearAlgebraError;
use crate::matrix::Matrix;
use crate::scalar::Scalar;

/// A dense 1-dimensional vector.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Vector<T> {
    data: Vec<T>,
}

impl<T> Vector<T> {
    /// Creates a vector from a contiguous `Vec<T>`.
    ///
    /// # Errors
    /// Returns `LinearAlgebraError::Empty` if data is empty.
    pub fn new(data: Vec<T>) -> Result<Self, LinearAlgebraError> {
        if data.is_empty() {
            Err(LinearAlgebraError::Empty("vector cannot be empty".to_owned()))
        } else {
            Ok(Self { data })
        }
    }

    /// Creates a vector without emptiness check (used internally).
    #[must_use]
    pub fn from_vec_unchecked(data: Vec<T>) -> Self {
        Self { data }
    }

    /// Creates a vector from a slice of cloned elements.
    pub fn from_slice(slice: &[T]) -> Result<Self, LinearAlgebraError>
    where
        T: Clone,
    {
        Self::new(slice.to_vec())
    }

    /// Returns the number of elements in the vector.
    #[must_use]
    pub fn len(&self) -> usize {
        self.data.len()
    }

    /// Returns `true` if the vector has no elements.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Returns a slice of the underlying vector data.
    #[must_use]
    pub fn as_slice(&self) -> &[T] {
        &self.data
    }

    /// Returns a mutable slice of the underlying vector data.
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        &mut self.data
    }

    /// Consumes the vector and returns the underlying `Vec<T>`.
    #[must_use]
    pub fn into_vec(self) -> Vec<T> {
        self.data
    }

    /// Returns a reference to the element at the specified index.
    #[must_use]
    pub fn get(&self, index: usize) -> Option<&T> {
        self.data.get(index)
    }

    /// Returns a mutable reference to the element at the specified index.
    pub fn get_mut(&mut self, index: usize) -> Option<&mut T> {
        self.data.get_mut(index)
    }

    /// Sets the value at the specified index.
    pub fn set(&mut self, index: usize, value: T) -> Result<(), LinearAlgebraError> {
        if let Some(elem) = self.data.get_mut(index) {
            *elem = value;
            Ok(())
        } else {
            Err(LinearAlgebraError::IndexOutOfBounds {
                row: index,
                col: 0,
                rows: self.data.len(),
                cols: 1,
            })
        }
    }

    /// Maps a function over all elements of the vector.
    pub fn map<U>(&self, mut f: impl FnMut(&T) -> U) -> Vector<U> {
        Vector {
            data: self.data.iter().map(&mut f).collect(),
        }
    }

    /// Fallibly maps a function over all elements of the vector.
    pub fn try_map<U>(
        &self,
        mut f: impl FnMut(&T) -> Result<U, LinearAlgebraError>,
    ) -> Result<Vector<U>, LinearAlgebraError> {
        let mut data = Vec::with_capacity(self.data.len());
        for item in &self.data {
            data.push(f(item)?);

impl<T: Scalar> Vector<T> {
    /// Creates a vector filled with zeros.
    pub fn zeros(len: usize) -> Result<Self, LinearAlgebraError> {
        if len == 0 {
            return Err(LinearAlgebraError::Empty("vector length must be >= 1".to_owned()));
        }
        Ok(Self {
            data: vec![T::zero(); len],
        })
    }

    /// Creates a vector filled with ones.
    pub fn ones(len: usize) -> Result<Self, LinearAlgebraError> {
        if len == 0 {
            return Err(LinearAlgebraError::Empty("vector length must be >= 1".to_owned()));
        }
        Ok(Self {
            data: vec![T::one(); len],
        })
    }

    /// Creates a vector by evaluating a generator function for each index.
    pub fn from_fn(len: usize, mut f: impl FnMut(usize) -> T) -> Result<Self, LinearAlgebraError> {
        if len == 0 {
            return Err(LinearAlgebraError::Empty("vector length must be >= 1".to_owned()));
        }
        let data = (0..len).map(&mut f).collect();
        Ok(Self { data })
    }

    /// Computes the dot (inner) product of two vectors.
    pub fn dot(&self, other: &Self) -> Result<T, LinearAlgebraError> {
        if self.len() != other.len() {
            return Err(LinearAlgebraError::DimensionMismatch(format!(
                "dot product of vectors with lengths {} and {}",
                self.len(),
                other.len()
            )));
        }
        let mut sum = T::zero();
        for (a, b) in self.data.iter().zip(other.data.iter()) {
            let prod = a.mul(b)?;
            sum = sum.add(&prod)?;
        }
        Ok(sum)
    }

    /// Computes the cross product of two 3-dimensional vectors.
    pub fn cross(&self, other: &Self) -> Result<Self, LinearAlgebraError> {
        if self.len() != 3 || other.len() != 3 {
            return Err(LinearAlgebraError::DimensionMismatch(format!(
                "cross product requires 3D vectors, got {} and {}",
                self.len(),
                other.len()
            )));
        }
        let a = &self.data;
        let b = &other.data;

        let c0 = a[1].mul(&b[2])?.sub(&a[2].mul(&b[1])?)?;
        let c1 = a[2].mul(&b[0])?.sub(&a[0].mul(&b[2])?)?;
        let c2 = a[0].mul(&b[1])?.sub(&a[1].mul(&b[0])?)?;

        Ok(Self {
            data: vec![c0, c1, c2],
        })
    }

    /// Computes the squared Euclidean norm: $\sum x_i^2$.
    pub fn norm_squared(&self) -> Result<T, LinearAlgebraError> {
        self.dot(self)
    }

    /// Computes the Euclidean ($L_2$) norm as `f64`.
    pub fn norm_l2(&self) -> Result<f64, LinearAlgebraError> {
        let mut sum = 0.0;
        for x in &self.data {
            let val = x.to_f64();
            sum += val * val;
        }
        Ok(sum.sqrt())
    }

    /// Computes the Manhattan ($L_1$) norm as `f64`.
    pub fn norm_l1(&self) -> f64 {
        self.data.iter().map(Scalar::abs_f64).sum()
    }

    /// Computes the Infinity ($L_\\infty$) norm as `f64`.
    pub fn norm_inf(&self) -> f64 {
        self.data
            .iter()
            .map(Scalar::abs_f64)
            .fold(0.0, f64::max)
    }
}

        }
        Ok(Vector { data })
    }
}

impl<T: Scalar> Vector<T> {
    /// Normalizes the vector into a unit vector of `f64`s.
    pub fn normalize(&self) -> Result<Vector<f64>, LinearAlgebraError> {
        let norm = self.norm_l2()?;
        if norm <= 1e-14 {
            return Err(LinearAlgebraError::SingularMatrix);
        }
        let data = self.data.iter().map(|x| x.to_f64() / norm).collect();
        Ok(Vector { data })
    }

    /// Converts this vector into a column matrix of size `len x 1`.
    pub fn to_column_matrix(&self) -> Matrix<T> {
        Matrix::from_vec_unchecked(self.len(), 1, self.data.clone())
    }

    /// Converts this vector into a row matrix of size `1 x len`.
    pub fn to_row_matrix(&self) -> Matrix<T> {
        Matrix::from_vec_unchecked(1, self.len(), self.data.clone())
    }

    /// Adds two vectors element-wise.
    pub fn add(&self, other: &Self) -> Result<Self, LinearAlgebraError> {
        if self.len() != other.len() {
            return Err(LinearAlgebraError::DimensionMismatch(format!(
                "cannot add vectors of lengths {} and {}",
                self.len(),
                other.len()
            )));
        }
        let mut data = Vec::with_capacity(self.len());
        for (a, b) in self.data.iter().zip(other.data.iter()) {
            data.push(a.add(b)?);
        }
        Ok(Self { data })
    }

    /// Subtracts two vectors element-wise.
    pub fn sub(&self, other: &Self) -> Result<Self, LinearAlgebraError> {
        if self.len() != other.len() {
            return Err(LinearAlgebraError::DimensionMismatch(format!(
                "cannot subtract vectors of lengths {} and {}",
                self.len(),
                other.len()
            )));
        }
        let mut data = Vec::with_capacity(self.len());
        for (a, b) in self.data.iter().zip(other.data.iter()) {
            data.push(a.sub(b)?);
        }
        Ok(Self { data })
    }

    /// Scales the vector by a scalar factor.
    pub fn scale(&self, factor: &T) -> Result<Self, LinearAlgebraError> {
        let mut data = Vec::with_capacity(self.len());
        for a in &self.data {
            data.push(a.mul(factor)?);
        }
        Ok(Self { data })
    }

    /// Negates the vector element-wise.
    pub fn neg(&self) -> Result<Self, LinearAlgebraError> {
        let mut data = Vec::with_capacity(self.len());
        for a in &self.data {
            data.push(a.neg()?);
        }
        Ok(Self { data })
    }
}

impl<T> Index<usize> for Vector<T> {
    type Output = T;
    fn index(&self, index: usize) -> &Self::Output {
        &self.data[index]
    }
}

impl<T> IndexMut<usize> for Vector<T> {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        &mut self.data[index]
    }
}

impl<T: fmt::Display> fmt::Display for Vector<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[")?;
        for (i, elem) in self.data.iter().enumerate() {
            if i > 0 {
                write!(f, ", ")?;
            }
            write!(f, "{elem}")?;
        }
        write!(f, "]")
    }
}

