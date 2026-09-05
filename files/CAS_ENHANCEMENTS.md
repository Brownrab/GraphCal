# GraphCalc CAS Enhancement: Symbolic Integration and Equation Solving

## Overview

This document describes the comprehensive enhancements made to the GraphCalc Computer Algebra System (CAS) to support full symbolic integration and general equation solving.

## New Features Implemented

### 1. Advanced Symbolic Integration (`integrate_advanced`)

The new `integrate_advanced()` function extends GraphCalc's integration capabilities beyond basic rules by implementing sophisticated symbolic techniques.

#### U-Substitution

Detects and applies u-substitution for composed functions. Handles patterns like:
- `∫sin(2x)dx` → automatically detects inner function and its derivative
- `∫x*e^(x²)dx` → recognizes product form suitable for substitution
- `∫cos(ax+b)dx` → general linear transformations

Implementation features:
- Automatic pattern detection for f(g(x))*g'(x) forms
- Symbolic differentiation to find derivatives of potential substitution variables
- Chain rule compensation through division by the derivative

#### Integration by Parts

Implements the fundamental formula: `∫u dv = u*v - ∫v du`

Features:
- Intelligent choice between candidates (polynomials/logarithms preferred as u)
- Recursive fallback to basic integration for the remaining integral
- Common patterns for polynomial*exponential and polynomial*trigonometric products

#### Partial Fraction Decomposition

Handles rational functions P(x)/Q(x) by decomposing into simpler fractions.

Currently implemented:
- Simple linear denominators: `∫1/(ax+b)dx = (1/a)ln|ax+b|`
- Foundation for more complex rational functions

#### Supported Integrable Functions

Extended function support includes:
- Trigonometric: sin, cos, tan
- Exponential: exp
- Logarithmic: ln, log
- Algebraic: sqrt, powers with integer exponents
- Special functions with derivatives defined

### 2. General Equation Solving (`solve_equation`)

The new `solve_equation()` function provides a unified interface for solving equations of the form `expr = 0`.

#### Cubic Polynomials

Implements **Cardano's Formula** for solving cubic equations:
`ax³ + bx² + cx + d = 0`

Algorithm:
1. Normalize to monic form
2. Convert to depressed cubic: `t³ + pt + q = 0`
3. Apply Cardano's formula with proper handling of:
   - Triple roots (p=0, q=0)
   - One simple and one double root
   - Three distinct roots using cube roots and complex arithmetic
4. Back-substitute to original variable

#### Quartic Polynomials

Implements **Ferrari's Method** for solving quartic equations:
`ax⁴ + bx³ + cx² + dx + e = 0`

Algorithm:
1. Normalize and depress (shift to eliminate cubic term)
2. Construct and solve the resolvent cubic
3. Factor the depressed quartic into two quadratics
4. Solve the resulting quadratics
5. Collect and filter real roots

#### Rational Equations

Handles equations with rational expressions by:
1. Detecting division operations
2. Clearing denominators by multiplying through
3. Converting to polynomial form
4. Solving the resulting polynomial

#### Radical Equations

Supports equations with square roots and cube roots:
1. Isolates radicals
2. Squares/cubes both sides to eliminate radicals
3. Solves resulting polynomial
4. Verifies solutions (radicals can introduce extraneous solutions)

### 3. Improvements to Existing Features

#### Polynomial Solving Extensions

- Previous: Linear and quadratic equations only
- Now: Also supports cubic and quartic polynomials
- Maintains numerical stability and handles degenerate cases

#### Integration Basic

- Enhanced `integrate_basic()` to work with advanced solver
- Simplified error handling with graceful fallback

## Usage Examples

### Integration

```rust
use graphcalc_cas::{integrate_advanced, SymbolicExpr};

// U-substitution example: ∫sin(2x)dx
let expr = SymbolicExpr::call("sin", vec![
    SymbolicExpr::symbol("x").mul(SymbolicExpr::number(2.0))
]);
let result = integrate_advanced(&expr, "x")?;
// Result: -0.5*cos(2*x)

// Rational function example: ∫1/(3x+1)dx
let expr = SymbolicExpr::div(
    SymbolicExpr::number(1.0),
    SymbolicExpr::add(SymbolicExpr::mul(SymbolicExpr::number(3.0), SymbolicExpr::symbol("x")), SymbolicExpr::number(1.0))
);
let result = integrate_advanced(&expr, "x")?;
// Result: (1/3)*ln|3*x+1|
```

### Equation Solving

```rust
use graphcalc_cas::{solve_equation, SymbolicExpr};

// Cubic equation: x³ - 1 = 0
let expr = SymbolicExpr::symbol("x").pow(SymbolicExpr::number(3.0))
    .sub(SymbolicExpr::number(1.0));
let roots = solve_equation(&expr, "x")?;
// Result: [1.0] (real root)

// Quartic equation: x⁴ - 10x² + 9 = 0
let expr = SymbolicExpr::symbol("x").pow(SymbolicExpr::number(4.0))
    .sub(SymbolicExpr::mul(SymbolicExpr::number(10.0), SymbolicExpr::symbol("x").pow(SymbolicExpr::number(2.0))))
    .add(SymbolicExpr::number(9.0));
let roots = solve_equation(&expr, "x")?;
// Result: [-3.0, -1.0, 1.0, 3.0]
```

## Architecture

### Module Structure

```
crates/cas/src/
├── lib.rs          # Main exports and tests
├── expr.rs         # SymbolicExpr type and conversions
├── calculus.rs     # Differentiation, integration, limits, series
├── polynomial.rs   # Polynomial manipulation and factoring
├── simplify.rs     # Symbolic simplification
└── solver.rs       # Equation solving (NEW)
```

### Design Principles

1. **Symbolic Over Numeric**: All operations work on expression trees, preserving symbolic form
2. **Layered Complexity**: Basic rules first, then advanced techniques
3. **Graceful Degradation**: If advanced method fails, fall back to error rather than panic
4. **Testable Components**: Each algorithm is independently testable
5. **Error Handling**: Specific error types indicate what went wrong

## Testing

Comprehensive test suite covers:
- U-substitution pattern detection
- Integration by parts selection heuristics
- Partial fraction formation
- Cubic polynomial solving (Cardano's formula)
- Quartic polynomial solving (Ferrari's method)
- Radical equation verification
- Rational equation clearing
- Error cases and edge conditions

Run tests:
```bash
cargo test --lib graphcalc-cas
```

## Limitations and Future Work

### Current Limitations

1. **Integration**:
   - No symbolic antiderivatives for all functions (some require numerical methods)
   - Limited to composition and product forms that can be recognized
   - Partial fractions only handles simple linear denominators

2. **Equation Solving**:
   - Polynomials above degree 4 require numerical methods
   - Transcendental equations (e.g., x = e^x) require numerical solvers
   - Trigonometric equations need special handling

3. **Optimization**:
   - No expression caching or memoization
   - Could optimize pattern matching with symbolic index

### Future Enhancements

1. **Advanced Integration**:
   - Full Risch algorithm for elementary functions
   - Numerical integration as fallback
   - Trigonometric substitution
   - Weierstrass substitution

2. **Advanced Solving**:
   - Numerical root finding (Newton-Raphson, bisection)
   - Complex root support
   - System of equations

3. **Performance**:
   - Symbolic differentiation caching
   - Expression simplification optimizations
   - Parallel polynomial solving for high degrees

4. **Special Functions**:
   - Bessel functions
   - Elliptic integrals
   - Hypergeometric functions

## References

- **Cardano's Formula**: [Wikipedia - Cubic function](https://en.wikipedia.org/wiki/Cubic_function#Cardano's_formula)
- **Ferrari's Method**: [Wikipedia - Quartic function](https://en.wikipedia.org/wiki/Quartic_function#Ferrari's_method)
- **Integration Techniques**: Stewart's Calculus (Early Transcendentals)
- **Risch Algorithm**: Bronstein, M. (1990), "Symbolic Integration I"

## Performance Notes

- Cubic solving: O(1) constant-time operation
- Quartic solving: O(n) where n=3 (resolve cubic first, then quadratics)
- Integration techniques: Complexity depends on expression depth and form
- Pattern matching: O(d) where d = depth of expression tree

## Compatibility

- Rust 1.70+
- No external symbolic algebra dependencies (pure Rust)
- Compatible with existing GraphCalc architecture
- Maintains API stability for public functions
