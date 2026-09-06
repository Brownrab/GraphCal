//! # GraphCalc Linear Algebra Crate
//!
//! Provides dense matrix and vector types, Gaussian elimination with step tracking,
//! reduced row echelon form (RREF), determinant, inverse, rank, linear system solvers ($Ax = b$),
//! matrix decompositions (LU, QR, Cholesky), and eigenvalue algorithms.
//!
//! Works seamlessly with both exact representations ([`graphcalc_numerics::Number`], [`num_rational::BigRational`])
//! and floating-point approximations (`f64`).

pub mod decomposition;
pub mod determinant;
pub mod eigen;
pub mod elimination;
pub mod error;
pub mod formatting;
pub mod inverse;
pub mod matrix;
pub mod rank;
pub mod scalar;
pub mod system;
pub mod vector;

pub use decomposition::{CholeskyDecomposition, LUDecomposition, QRDecomposition};
pub use determinant::determinant;
pub use eigen::{EigenPair, eigen_2x2, power_iteration};
pub use elimination::{
    EliminationHistory, EliminationStep, RowOperation, find_pivots, gauss_jordan_elimination,
    gaussian_elimination, ref_matrix, rref_matrix,
};
pub use error::LinearAlgebraError;
pub use formatting::{
    format_elimination_history, to_grid_string, to_latex_matrix, to_latex_vector,
};
pub use inverse::{inverse, inverse_with_steps};
pub use matrix::Matrix;
pub use rank::{nullity, rank};
pub use scalar::Scalar;
pub use system::{
    LinearSystemSolution, column_space, nullspace, row_space, solve_linear_system,
    solve_matrix_system,
};
pub use vector::Vector;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rank::{nullity, rank};
    use graphcalc_numerics::Number;
    use proptest::prelude::*;

    #[test]
    fn matrix_basic_creation_and_indexing() {
        let mat = Matrix::new(2, 2, vec![1.0, 2.0, 3.0, 4.0]).unwrap();
        assert_eq!(mat[(0, 0)], 1.0);
        assert_eq!(mat[(0, 1)], 2.0);
        assert_eq!(mat[(1, 0)], 3.0);
        assert_eq!(mat[(1, 1)], 4.0);
        assert_eq!(mat.shape(), (2, 2));
    }

    #[test]
    fn matrix_multiplication_exact() {
        let a = Matrix::from_2d(&[
            vec![Number::from_i64(1), Number::from_i64(2)],
            vec![Number::from_i64(3), Number::from_i64(4)],
        ])
        .unwrap();

        let b = Matrix::from_2d(&[
            vec![Number::from_i64(2), Number::from_i64(0)],
            vec![Number::from_i64(1), Number::from_i64(2)],
        ])
        .unwrap();

        let c = a.mul(&b).unwrap();
        assert_eq!(c[(0, 0)], Number::from_i64(4));
        assert_eq!(c[(0, 1)], Number::from_i64(4));
        assert_eq!(c[(1, 0)], Number::from_i64(10));
        assert_eq!(c[(1, 1)], Number::from_i64(8));
    }

    #[test]
    fn vector_dot_and_cross_product() {
        let v1 = Vector::new(vec![1.0, 2.0, 3.0]).unwrap();
        let v2 = Vector::new(vec![4.0, 5.0, 6.0]).unwrap();
        assert_eq!(v1.dot(&v2).unwrap(), 32.0);

        let cross = v1.cross(&v2).unwrap();
        assert_eq!(cross[0], -3.0);
        assert_eq!(cross[1], 6.0);
        assert_eq!(cross[2], -3.0);
    }

    #[test]
    fn gaussian_elimination_and_rref_exact() {
        // [ 2 1 -1 | 8 ]
        // [ -3 -1 2 | -11 ]
        // [ -2 1 2 | -3 ]
        let a = Matrix::from_2d(&[
            vec![
                Number::from_i64(2),
                Number::from_i64(1),
                Number::from_i64(-1),
                Number::from_i64(8),
            ],
            vec![
                Number::from_i64(-3),
                Number::from_i64(-1),
                Number::from_i64(2),
                Number::from_i64(-11),
            ],
            vec![
                Number::from_i64(-2),
                Number::from_i64(1),
                Number::from_i64(2),
                Number::from_i64(-3),
            ],
        ])
        .unwrap();

        let history = gauss_jordan_elimination(&a).unwrap();
        assert!(!history.steps.is_empty());
        let rref = history.final_matrix;

        // Solution: x = 2, y = 3, z = -1
        assert_eq!(rref[(0, 3)], Number::from_i64(2));
        assert_eq!(rref[(1, 3)], Number::from_i64(3));
        assert_eq!(rref[(2, 3)], Number::from_i64(-1));
    }

    #[test]
    fn determinant_exact_rational() {
        let a = Matrix::from_2d(&[
            vec![
                Number::from_i64(6),
                Number::from_i64(1),
                Number::from_i64(1),
            ],
            vec![
                Number::from_i64(4),
                Number::from_i64(-2),
                Number::from_i64(5),
            ],
            vec![
                Number::from_i64(2),
                Number::from_i64(8),
                Number::from_i64(7),
            ],
        ])
        .unwrap();

        let det = determinant(&a).unwrap();
        assert_eq!(det, Number::from_i64(-306));
    }

    #[test]
    fn matrix_inverse_exact() {
        let a = Matrix::from_2d(&[
            vec![Number::from_i64(4), Number::from_i64(7)],
            vec![Number::from_i64(2), Number::from_i64(6)],
        ])
        .unwrap();

        let inv = inverse(&a).unwrap();
        let prod = a.mul(&inv).unwrap();
        let identity = Matrix::identity(2).unwrap();
        assert_eq!(prod, identity);
    }

    #[test]
    fn linear_system_unique_solve() {
        let a = Matrix::from_2d(&[
            vec![
                Number::from_i64(1),
                Number::from_i64(1),
                Number::from_i64(1),
            ],
            vec![
                Number::from_i64(0),
                Number::from_i64(2),
                Number::from_i64(5),
            ],
            vec![
                Number::from_i64(2),
                Number::from_i64(5),
                Number::from_i64(-1),
            ],
        ])
        .unwrap();

        let b = Vector::new(vec![
            Number::from_i64(6),
            Number::from_i64(-4),
            Number::from_i64(27),
        ])
        .unwrap();

        let solution = solve_linear_system(&a, &b).unwrap();
        match solution {
            LinearSystemSolution::Unique(x) => {
                assert_eq!(x[0], Number::from_i64(5));
                assert_eq!(x[1], Number::from_i64(3));
                assert_eq!(x[2], Number::from_i64(-2));
            }
            _ => panic!("expected unique solution"),
        }
    }

    #[test]
    fn linear_system_inconsistent() {
        let a = Matrix::from_2d(&[
            vec![Number::from_i64(1), Number::from_i64(1)],
            vec![Number::from_i64(1), Number::from_i64(1)],
        ])
        .unwrap();

        let b = Vector::new(vec![Number::from_i64(1), Number::from_i64(2)]).unwrap();
        let solution = solve_linear_system(&a, &b).unwrap();
        assert_eq!(solution, LinearSystemSolution::Inconsistent);
    }

    #[test]
    fn linear_system_infinite_solutions() {
        let a = Matrix::from_2d(&[
            vec![
                Number::from_i64(1),
                Number::from_i64(1),
                Number::from_i64(1),
            ],
            vec![
                Number::from_i64(2),
                Number::from_i64(2),
                Number::from_i64(2),
            ],
        ])
        .unwrap();

        let b = Vector::new(vec![Number::from_i64(1), Number::from_i64(2)]).unwrap();
        let solution = solve_linear_system(&a, &b).unwrap();
        match solution {
            LinearSystemSolution::Infinite {
                nullspace_basis,
                free_variables,
                ..
            } => {
                assert_eq!(free_variables.len(), 2);
                assert_eq!(nullspace_basis.len(), 2);
            }
            _ => panic!("expected infinite solutions"),
        }
    }

    #[test]
    fn lu_decomposition_test() {
        let a = Matrix::from_2d(&[
            vec![2.0, 1.0, 1.0],
            vec![4.0, -6.0, 0.0],
            vec![-2.0, 7.0, 2.0],
        ])
        .unwrap();

        let lu = LUDecomposition::decompose(&a).unwrap();
        let b = Vector::new(vec![5.0, -2.0, 9.0]).unwrap();
        let x = lu.solve(&b).unwrap();

        let ax = a.mul_vector(&x).unwrap();
        for (i, elem) in ax.as_slice().iter().enumerate() {
            assert!((elem - b[i]).abs() < 1e-10);
        }
    }

    #[test]
    fn qr_decomposition_test() {
        let a = Matrix::from_2d(&[
            vec![12.0, -51.0, 4.0],
            vec![6.0, 167.0, -68.0],
            vec![-4.0, 24.0, -41.0],
        ])
        .unwrap();

        let qr = QRDecomposition::decompose(&a).unwrap();
        let q_trans = qr.q.transpose();
        let identity = q_trans.mul(&qr.q).unwrap();

        for r in 0..3 {
            for c in 0..3 {
                let expected = if r == c { 1.0 } else { 0.0 };
                assert!((identity[(r, c)] - expected).abs() < 1e-10);
            }
        }

        let reconstructed = qr.q.mul(&qr.r).unwrap();
        for r in 0..3 {
            for c in 0..3 {
                assert!((reconstructed[(r, c)] - a[(r, c)]).abs() < 1e-10);
            }
        }
    }

    #[test]
    fn cholesky_decomposition_test() {
        let a = Matrix::from_2d(&[
            vec![4.0, 12.0, -16.0],
            vec![12.0, 37.0, -43.0],
            vec![-16.0, -43.0, 98.0],
        ])
        .unwrap();

        let cholesky = CholeskyDecomposition::decompose(&a).unwrap();
        let l_t = cholesky.l.transpose();
        let reconstructed = cholesky.l.mul(&l_t).unwrap();

        for r in 0..3 {
            for c in 0..3 {
                assert!((reconstructed[(r, c)] - a[(r, c)]).abs() < 1e-10);
            }
        }
    }

    #[test]
    fn eigen_2x2_test() {
        let a = Matrix::from_2d(&[vec![2.0, 1.0], vec![1.0, 2.0]]).unwrap();
        let pairs = eigen_2x2(&a).unwrap();
        assert_eq!(pairs.len(), 2);
        assert!((pairs[0].eigenvalue - 3.0).abs() < 1e-10);
        assert!((pairs[1].eigenvalue - 1.0).abs() < 1e-10);
    }

    #[test]
    fn formatting_latex_and_grid() {
        let a = Matrix::from_2d(&[vec![1, 2], vec![3, 4]]).unwrap();
        let latex = to_latex_matrix(&a);
        assert!(latex.contains("\\begin{pmatrix}"));
        assert!(latex.contains("1 & 2"));
        assert!(latex.contains("3 & 4"));

        let grid = to_grid_string(&a);
        assert!(grid.contains('┌'));
        assert!(grid.contains('┘'));
    }

    proptest! {
        #[test]
        fn matrix_addition_is_commutative(
            a00 in -100i64..100, a01 in -100i64..100,
            a10 in -100i64..100, a11 in -100i64..100,
            b00 in -100i64..100, b01 in -100i64..100,
            b10 in -100i64..100, b11 in -100i64..100,
        ) {
            let a = Matrix::from_2d(&[
                vec![Number::from_i64(a00), Number::from_i64(a01)],
                vec![Number::from_i64(a10), Number::from_i64(a11)],
            ]).unwrap();

            let b = Matrix::from_2d(&[
                vec![Number::from_i64(b00), Number::from_i64(b01)],
                vec![Number::from_i64(b10), Number::from_i64(b11)],
            ]).unwrap();

            let a_plus_b = a.add(&b).unwrap();
            let b_plus_a = b.add(&a).unwrap();
            prop_assert_eq!(a_plus_b, b_plus_a);
        }

        #[test]
        fn matrix_transpose_multiplication_property(
            a00 in -20i64..20, a01 in -20i64..20,
            a10 in -20i64..20, a11 in -20i64..20,
            b00 in -20i64..20, b01 in -20i64..20,
            b10 in -20i64..20, b11 in -20i64..20,
        ) {
            let a = Matrix::from_2d(&[
                vec![Number::from_i64(a00), Number::from_i64(a01)],
                vec![Number::from_i64(a10), Number::from_i64(a11)],
            ]).unwrap();

            let b = Matrix::from_2d(&[
                vec![Number::from_i64(b00), Number::from_i64(b01)],
                vec![Number::from_i64(b10), Number::from_i64(b11)],
            ]).unwrap();

            let ab_t = a.mul(&b).unwrap().transpose();
            let bt_at = b.transpose().mul(&a.transpose()).unwrap();
            prop_assert_eq!(ab_t, bt_at);
        }

        #[test]
        fn rank_plus_nullity_equals_cols(
            a00 in -10i64..10, a01 in -10i64..10, a02 in -10i64..10,
            a10 in -10i64..10, a11 in -10i64..10, a12 in -10i64..10,
        ) {
            let a = Matrix::from_2d(&[
                vec![Number::from_i64(a00), Number::from_i64(a01), Number::from_i64(a02)],
                vec![Number::from_i64(a10), Number::from_i64(a11), Number::from_i64(a12)],
            ]).unwrap();

            let r = rank(&a).unwrap();
            let n = nullity(&a).unwrap();
            prop_assert_eq!(r + n, a.cols());
        }
    }
}
