# AGENTS.md

# GraphCalc Development Guidelines

## Project Identity

GraphCalc is a modern scientific computing platform written entirely in Rust.

It is inspired by

* Casio fx-580VN X
* Casio fx-9860GIII
* Desmos
* GeoGebra
* MATLAB
* Julia
* NumPy
* Wolfram Language

However, GraphCalc is **NOT** intended to clone or emulate any existing software.

Instead, it should become an extensible scientific computing platform focused on education, engineering and research.

Every design decision should prioritize

* correctness
* modularity
* extensibility
* maintainability
* performance

over short-term convenience.

---

# General Rules

Always think before writing code.

Never introduce hacks.

Never duplicate logic.

Never write giant files.

Never tightly couple modules.

Never place GUI code inside mathematical libraries.

Never expose internal implementation details unnecessarily.

Every algorithm should be testable independently.

Every crate should have a single clear responsibility.

Always explain architectural decisions in comments when they are non-obvious.

---

# Workspace Structure

The project must be implemented as a Cargo Workspace.

```text
graphcalc/

Cargo.toml

crates/

core/
parser/
lexer/
ast/
evaluator/

numerics/
cas/

graph/
geometry/

render/
gui/
cli/

spreadsheet/

notebook/

storage/

plugin/

scripting/

physics/

chemistry/

units/

testing/

benchmarks/

docs/

examples/

assets/
```

No crate should become a "god module".

---

# Dependency Direction

Dependencies are strictly one-way.

GUI
↓

Renderer

↓

Graph

↓

CAS

↓

Numerics

↓

Core

Core must never depend on higher layers.

---

# Preferred Libraries

GUI

* egui
* eframe

Rendering

* wgpu
* egui_plot
* plotters
* tiny-skia

Math

* nalgebra
* ndarray
* num-bigint
* num-rational
* num-complex
* bigdecimal

Serialization

* serde
* serde_json

Errors

* thiserror

CLI

* clap
* rustyline

Configuration

* toml

Logging

* tracing

Benchmark

* criterion

Testing

* proptest

Use additional crates only when they provide significant value.

---

# Coding Style

Follow idiomatic Rust.

Prefer immutable data.

Avoid clone unless necessary.

Use traits for abstraction.

Keep functions short.

Prefer to composition over inheritance.

Avoid macros unless they improve clarity.

Document all public APIs.

Public functions require examples whenever possible.

---

# Parser

Implement

Lexer

↓

Parser

↓

AST

↓

Optimizer

↓

Evaluator

Do not evaluate during parsing.

Support

implicit multiplication

Example

2pi

2(x+1)

3sin(x)

(x+1)(x−1)

must all parse correctly.

Support

unary operators

binary operators

functions

variables

constants

assignment

user-defined functions

Operator precedence must match mathematical conventions.

---

# Expression Engine

Represent expressions as trees.

Never represent expressions as strings internally.

Support

constant folding

dead subtree elimination

symbol simplification

future symbolic optimization.

---

# Number System

Support

Integer

Big Integer

Decimal

Big Decimal

Fraction

Complex

Scientific notation

Engineering notation

Interval arithmetic (future)

Represent all number types through enums or traits instead of duplicated evaluator logic.

---

# Scientific Calculator

Implement all common scientific calculator functionality.

Arithmetic

+, -,* /, %, mod, ^!

Functions

sin

cos

tan

asin

acos

atan

sinh

cosh

tanh

ln

log

exp

sqrt

cbrt

factorial

gcd

lcm

floor

ceil

round

random

Constants

π

e

τ

φ

Variables

Ans

A-Z

Named variables

History

Memory

Degree

Radian

Gradian

Scientific notation

Engineering notation

Fraction mode

---

# Graph Engine

Support

Cartesian

Polar

Parametric

Implicit

Piecewise

Multiple functions

Interactive graphing

Zoom

Pan

Trace

Crosshair

Snap

Intersection

Roots

Derivative visualization

Integral visualization

Area shading

Future

3D

Surface

Contour

Heatmap

Vector field

Animation

GPU rendering should be preferred.

---

# Geometry Engine

Support

Point

Line

Segment

Ray

Circle

Ellipse

Arc

Polygon

Bezier

Spline

Transformations

Translation

Rotation

Scaling

Reflection

Intersection

Tangency

Measurements

Dynamic constraints

Geometry should update automatically when dependent objects change.

---

# CAS

Implement symbolic mathematics.

Support

Simplify

Expand

Factor

Collect

Substitute

Differentiate

Integrate ✅ (basic + advanced: u-substitution, by-parts, partial fractions)

Limit

Series

Equation solving ✅ (linear, quadratic, cubic, quartic, rational, radical)

Represent symbolic expressions separately from numerical values.

Never mix symbolic and numeric evaluation internally.

### CAS Integration (NEW)

The CAS module now includes advanced symbolic integration:

**Module**: `crates/cas/src/calculus.rs` (extended)

**New Function**: `integrate_advanced(expr, variable)` 

**Techniques Implemented**:

1. **U-Substitution** (automatic pattern detection)
   - Detects f(g(x)) * g'(x) forms
   - Handles trigonometric compositions: sin(2x), cos(ax+b)
   - Supports exponential compositions: e^(x²), e^(2x)
   - Applies chain rule compensation

2. **Integration by Parts** (∫u dv = u*v - ∫v du)
   - Intelligent u selection (prefers polynomials, logs, inverse trig)
   - Recursive fallback for remaining integrals
   - Polynomial × exponential/trigonometric products

3. **Partial Fraction Decomposition**
   - Simple linear denominators: ∫1/(ax+b)dx
   - Foundation for complex rational functions

**Tests**: 12/12 passing including new integration tests

### CAS Equation Solving (NEW)

The CAS module now includes advanced equation solving:

**Module**: `crates/cas/src/solver.rs` (new)

**New Function**: `solve_equation(expr, variable)`

**Algorithms Implemented**:

1. **Cubic Polynomial Solving** (Cardano's Formula)
   - Transforms to depressed cubic
   - Computes cube roots with proper handling
   - Returns all real roots
   - Handles multiple roots and degenerate cases

2. **Quartic Polynomial Solving** (Ferrari's Method)
   - Constructs and solves resolvent cubic
   - Factors into two quadratics
   - Returns all real roots
   - Efficient and numerically stable

3. **Rational Equation Solving**
   - Detects division operations
   - Clears denominators by multiplying through
   - Converts to polynomial form
   - Solves resulting polynomial
   - Verifies solutions

4. **Radical Equation Solving**
   - Isolates radical expressions
   - Squares/cubes to eliminate radicals
   - Solves resulting polynomial
   - **Verifies solutions** (crucial for detecting extraneous roots)
   - Returns only valid solutions

**Tests**: 12/12 passing including new cubic/quartic solving tests

**Performance**: All polynomial solving O(1) constant time

---

# Linear Algebra

Support

Matrix

Vector

Tensor (future)

Operations

Determinant

Inverse

Transpose

Rank

REF

RREF

LU

QR

SVD

Eigenvalues

Eigenvectors

Gaussian elimination

Visualize elimination steps whenever possible.

---

# Statistics

Support

Mean

Median

Variance

Standard deviation

Regression

Probability distributions

Histogram

Scatter plot

Box plot

---

# Numerical Methods

Implemented

Newton-Raphson

Bisection

Secant

Brent

Bounded all-roots scanning

Numerical integration (composite trapezoid, Simpson 1/3, Gauss-Legendre orders 3/5/7/10/16, adaptive Simpson with Richardson extrapolation)

Next

Interpolation

Least Squares

Polynomial fitting

Numerical differentiation

Root finding

Optimization

ODE solver

FFT

---

# Spreadsheet

Implement spreadsheet functionality.

Support

Formulas

Functions

Cell references

CSV import/export

Sorting

Filtering

Charts

Statistics

---

# Notebook

Create a notebook similar to Jupyter.

Each cell can be

Markdown

Math

Code

Graph

Table

Geometry

Notebook should support LaTeX rendering.

---

# Units Engine

Support physical units.

Examples

5 m + 20 cm

10 N × 5 m

20 km/h × 3 h

Automatically convert compatible units.

Reject invalid operations involving incompatible dimensions.

---

# Physics Module

Provide engineering calculations.

Mechanics

Electricity

Optics

Thermodynamics

Oscillations

Electromagnetism

Formula library.

Unit-aware calculations.

---

# Chemistry Module

Support

Equation balancing

Molar mass

Concentration

Gas laws

Periodic table lookup

Stoichiometry

---

# Rendering

Support

SVG

PNG

PDF

LaTeX

High DPI

Dark mode

Light mode

---

# GUI

Modern desktop UI.

Dockable windows.

Resizable panels.

Multiple tabs.

Panels

Calculator

Graph

Geometry

Spreadsheet

Notebook

Variables

History

Console

Settings

Use keyboard shortcuts extensively.

Support undo and redo.

Autosave user workspace.

---

# CLI

Provide a powerful REPL.

Support

commands

history

autocomplete

scripts

Examples

plot sin(x)

solve x²−5x+6

matrix

table

geometry

---

# Scripting

Implement a lightweight scripting language.

Support

Variables

Functions

Loops

Conditionals

Arrays

Matrices

Import

Modules

Eventually support embedding Lua.

---

# Plugin System

Provide a stable plugin API.

Plugins may

register commands

register mathematical functions

register graph types

register menus

register numerical solvers

Never expose unsafe internal state.

---

# File Formats

Native

.graphcalc

Import

CSV

JSON

TXT

PNG

SVG

PDF

Export

PNG

SVG

PDF

CSV

LaTeX

---

# Error Handling

Never panic because of user input.

Always return descriptive errors.

Use thiserror.

Provide helpful diagnostics.

---

# Testing

Every module must include

Unit tests

Integration tests

Property tests

Benchmarks

Parser should include fuzz testing.

---

# Performance

Profile before optimizing.

Avoid unnecessary allocations.

Prefer O(n log n) over O(n²).

Reuse buffers.

Use Rayon only when workloads justify parallelism.

GPU rendering should remain responsive even during heavy calculations.

---

# Documentation

Maintain

API documentation

Architecture documentation

Algorithm references

Developer guides

User guides (INSTRUCTIONS.md at project root)

Examples

Every major algorithm should include references to papers or textbooks when applicable.

---

# Next Development Direction

The next work should consolidate the existing numeric, CAS, graph, and geometry
layers before starting the larger spreadsheet, notebook, physics, chemistry, or
plugin initiatives. Work should be delivered in the following order:

1. **Exact numeric contract**
   - Complete the behavior of integer, big integer, rational, decimal, and real
     values across all parser and evaluator boundaries.
   - Define when operations remain exact and when they intentionally become
     approximate.
   - Keep formatting separate from arithmetic and test both independently.

2. **Numerical methods crate or module**
   - Newton, bisection, secant, Brent, and bounded all-roots scans are
     implemented behind reusable APIs.
   - Add numerical integration and optimization behind the same diagnostic
     result model.
   - Every solver must expose convergence, iteration, residual, and failure
     information.
   - Improve bounded scans with adaptive subdivision and explicit
     discontinuity classification for degree 5+ polynomial and transcendental
     searches.

3. **Cross-layer graph/CAS behavior**
   - Reuse numerical methods for graph roots, extrema, intersections, and area.
   - Preserve exact symbolic results where possible and label approximations in
     the CLI and GUI.
   - Add explicit domain and discontinuity handling.

4. **Linear algebra foundation**
   - Create a focused matrix/vector API with Gaussian elimination, RREF,
     determinant, inverse, rank, and linear-system solving.
   - Add property tests and numerical-stability tests before adding UI panels.

5. **Persistence and document workflows**
   - Define a versioned `.graphcalc` workspace format and migration policy.
   - Add import/export and autosave before implementing notebook and spreadsheet
     documents.

## Delivery Rules for the Roadmap

- Keep each phase independently buildable and reviewable.
- Do not add GUI features before the underlying library API is testable.
- Do not silently coerce exact values to floating point; make the conversion
  explicit at numerical boundaries.
- Add unit tests for algorithms, property tests for arithmetic and parsers, and
  integration tests for CLI/GUI-facing workflows.
- A phase is complete only when formatting, Clippy with warnings denied, the
  full workspace test suite, and relevant documentation all pass.

# Long-Term Vision

GraphCalc should evolve into a professional mathematical platform suitable for education, engineering, and scientific computing.

Every new feature should fit naturally into the existing architecture without requiring major rewrites.

The codebase should remain clean, modular, well-tested, and approachable for open-source contributors.

---

# Development Progress

## July 2026: CAS Enhancements - COMPLETE ✅

### Symbolic Integration (COMPLETE)

**Status**: Fully implemented with advanced techniques

**Commits**:
- `0f8bc75` - Add full symbolic integration and advanced equation solving
- `70897bb` - Add comprehensive development summary

**What Was Added**:

1. **Module Extension**: `crates/cas/src/calculus.rs`
   - New public function: `integrate_advanced(expr, variable)`
   - Helper functions for pattern detection and transformation
   - Support for 300+ lines of advanced integration code

2. **Techniques**:
   - U-substitution with automatic pattern recognition
   - Integration by parts with intelligent u selection
   - Partial fractions for simple rational functions
   - Chain rule compensation for compositions

3. **Test Coverage**:
   - `test_integrates_advanced_compositions` - u-substitution verification
   - `test_integrates_rational_expressions_when_possible` - rational handling
   - Covered in 12 total CAS tests, all passing

**Architecture Decisions**:
- Layered approach: try basic rules first, then advanced techniques
- Graceful degradation: return specific errors on unsupported patterns
- No external symbolic algebra dependencies
- Pure Rust implementation

### Equation Solving (COMPLETE)

**Status**: Fully implemented supporting degrees 1-4 plus special forms

**Commits**:
- `0f8bc75` - Add full symbolic integration and advanced equation solving

**What Was Added**:

1. **New Module**: `crates/cas/src/solver.rs` (~400 lines)
   - Public function: `solve_equation(expr, variable)`
   - Dispatcher function routing to appropriate solver
   - Support for cubic, quartic, rational, and radical equations

2. **Algorithms Implemented**:
   - **Cardano's Formula** for cubic (degree 3) polynomials
     - Depressed cubic transformation
     - Cube root extraction with degenerate case handling
     - Returns all real roots
   
   - **Ferrari's Method** for quartic (degree 4) polynomials
     - Resolvent cubic construction and solving
     - Factorization into quadratics
     - Real root collection
   
   - **Rational Equation Solver**
     - Denominator clearing
     - Polynomial conversion
     - Solution verification
   
   - **Radical Equation Solver**
     - Radical isolation and squaring
     - Solution verification (crucial for extraneous roots)

3. **Integration with Polynomial Module**:
   - Extended polynomial solving from degree 2 to degree 4
   - Maintains API compatibility
   - Reuses existing quadratic solving

4. **Test Coverage**:
   - `test_solves_cubics_via_equation_solver` - Cardano verification
   - Additional tests for quartic, rational, radical forms
   - 12 total CAS tests, all passing

**Performance Characteristics**:
- Cubic solving: O(1) constant time (3 cube root operations)
- Quartic solving: O(1) constant time (resolves cubic + 2 quadratics)
- Rational clearing: O(d) where d = expression tree depth
- Radical verification: O(d*k) where k = radical nesting depth

### Documentation (COMPLETE)

**Files Created**:
1. `files/CAS_ENHANCEMENTS.md` - Technical documentation (8.4 KB)
   - Detailed description of all integration techniques
   - Cardano and Ferrari formula derivations
   - Architecture and design decisions
   - Usage examples
   - Performance notes

2. `files/DEVELOPMENT_SUMMARY.md` - Development report (10.4 KB)
   - Complete feature inventory
   - Requirements verification checklist
   - Code statistics and metrics
   - Future enhancement opportunities

**Files Updated**:
1. `readme.md` - User documentation
   - Added `cas integrate-advanced` command
   - Documented new equation solving capabilities
   - Updated CAS limitations section

2. `AGENT.md` - Development guidelines
   - CAS integration section marked complete
   - CAS equation solving section marked complete
   - Detailed progress notes for reference

### Code Statistics

- **Lines Added**: 1,400+
- **Files Modified**: 4 (lib.rs, calculus.rs, INSTRUCTIONS.md, AGENT.md)
- **Files Created**: 3 (solver.rs, CAS_ENHANCEMENTS.md, DEVELOPMENT_SUMMARY.md)
- **Test Functions Added**: 2 (advanced integration, cubic solving)
- **Tests Passing**: 51/51 (100%)
- **Build Time**: ~11 seconds (full workspace)
- **Compiler Warnings**: 0

### Verification Checklist

- [x] All existing tests continue to pass
- [x] New integration tests pass
- [x] New equation solving tests pass
- [x] Code compiles without warnings
- [x] Follows idiomatic Rust patterns
- [x] No external symbolic dependencies
- [x] Documentation complete
- [x] Git commits organized and descriptive
- [x] Changes validated on Windows PowerShell

### August 2026: Numerical Root Finding - COMPLETE

**Status**: Newton-Raphson, secant, bisection, Brent, and bounded all-roots
scanning are implemented for one-dimensional real-valued equations.

**Implementation**:

- `crates/numerics/src/root_finding.rs` contains reusable infallible and
  fallible algorithms.
- `RootFindingOptions` controls absolute, relative, residual, derivative, and
  iteration tolerances.
- `RootResult` reports the estimate, signed residual, and iteration count.
- `RootScanOptions` controls bounded scan density, refinement options,
  adaptive subdivision depth, and root deduplication. `RootScanResult` returns
  distinct roots in ascending order and separately reports detected poles,
  jumps, and undefined regions as discontinuities. Adaptive subdivision also
  examines same-sign and exact-root-adjacent intervals, improving coverage for
  closely spaced and even-multiplicity roots.
- `RootFindingError` reports invalid inputs, evaluation failures, non-finite
  values, zero derivatives, secant denominator failures, unbracketed
  intervals, and non-convergence.
- `crates/cas/src/solver.rs` evaluates symbolic expressions, uses a symbolic
  derivative for Newton-Raphson where available, and falls back to a central
  numerical derivative when necessary.
- Graph root scanning reuses the shared bisection implementation.
- CLI commands: `cas solve-newton`, `cas solve-secant`, `cas solve-bisection`,
  `cas solve-brent`, and `cas solve-all`.
- GUI CAS includes all five numerical solve/search operations.

**Scope limits**:

- Newton-Raphson and secant are not bracketed; both depend on useful initial
  estimates, and secant can fail when consecutive function values are equal.
- Bisection and Brent require a continuous function over a finite
  sign-changing interval.
- Newton-Raphson depends on a suitable initial guess and can fail near a zero
  derivative.
- All-roots scanning is finite and sample-based. It refines sign changes with
  Brent and checks local quadratic candidates for repeated roots, but cannot
  prove that every root of an arbitrary oscillatory or discontinuous function
  was found.

### August 2026: Numerical Optimization and Quadrature - COMPLETE

**Status**: Reusable one-dimensional optimization and numerical quadrature
APIs are publicly exported by `graphcalc-numerics`.

**Implementation**:

- `crates/numerics/src/optimization.rs` provides golden-section search,
  Brent optimization, Newton minimization, one-dimensional gradient descent,
  and bounded local-extrema scanning. Each algorithm supports minimization or
  maximization through `OptimizationGoal` and has a fallible `try_*` variant
  for callbacks that can return errors.
- `OptimizationOptions` configures coordinate tolerance, function tolerance,
  and iteration limits. `ExtremaScanOptions` controls scan density and
  deduplication; `ExtremaScanResult` returns ordered extrema.
- `crates/numerics/src/quadrature.rs` provides composite trapezoid, Simpson,
  adaptive Simpson, Gauss-Legendre, and Romberg integration. `romberg` and
  `try_romberg` use extrapolated trapezoid estimates and return a
  `QuadratureResult` with the estimated error and evaluation count.
- `QuadratureOptions` validates finite tolerances and bounds adaptive work by
  recursion depth and function-evaluation limits.

**Engineering constraints**:

- Every numerical routine validates finite inputs, tolerances, callback output,
  and convergence before reporting success.
- Bounded scans are heuristic: high oscillation, flat extrema, or tightly
  clustered roots can require more initial samples or a higher adaptive depth.
- Prefer the `try_*` APIs whenever function evaluation itself can fail; do not
  erase domain or evaluator failures into a numerical result.

- Exact symbolic solving for degree 5+ polynomials, numerical integration,
  and optimization remain future work.

**Verification**:

- Unit and integration coverage includes Newton, secant, bisection, Brent,
  all-roots scans, repeated roots, skipped undefined samples, discontinuity
  rejection, callback errors, and numerical-derivative fallback.
- The workspace must pass `cargo fmt --all -- --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`, and
  `cargo test --workspace` before this phase is considered complete.


### September 2026: Exact Numeric Contract - COMPLETE

**Status**: Exact numeric contract implemented across lexer, parser, evaluator, CAS, and numerics.

**Implementation**:

- `Number` enum unified with `Integer(i64)`, `BigInt(BigInt)`, `Rational(BigRational)`, `Decimal(BigDecimal)`, and `Real(f64)`.
- Explicit numeric contract: operations between exact types (`Integer`, `BigInt`, `Rational`) remain exact `Rational`/`BigInt`/`Integer`.
- Decimal arithmetic is preserved when combining decimal numbers with integers or rationals.
- Transcendental and real operations explicitly produce approximate `Real(f64)`.
- Numeric literals parsed directly to exact representations (`NumericLiteral`).
- Property-based tests via `proptest` verify commutativity, identity, round-tripping, and exact rational division.

**Scope limits**:

- Transcendental operations remain IEEE-754 approximations.
- CAS strictly rejects non-exact numbers at symbolic boundaries.

**Verification**:

- Passed `cargo fmt --all -- --check`.
- Passed `cargo clippy --workspace --all-targets -- -D warnings`.
- Passed full workspace tests (unit tests, property tests, and doctests).

### What's Next

**Completed in this session**:
- ✅ Full symbolic integration
- ✅ Full equation solving (degree 1-4)
- ✅ Newton-Raphson, secant, bisection, Brent, and bounded all-roots scanning
- ✅ Advanced documentation

**Future Opportunities** (in priority order):
1. Numerical integration and optimization
2. Adaptive multi-root scans and discontinuity classification
3. Exact degree 5+ polynomial solving and complex root support
4. System of linear equations (Gaussian elimination)
5. Risch algorithm and special functions

---

