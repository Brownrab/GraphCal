# GraphCalc User Instructions

GraphCalc is a Rust scientific calculator and graphing workspace. This guide is for using the current program. `AGENT.md` is for development architecture rules.

## Requirements

- Rust toolchain with Cargo.
- A desktop environment for the GUI.

Check your toolchain:

```powershell
rustc --version
cargo --version
```

## Run The Program

Run the desktop graph calculator:

```powershell
cargo run -p graphcalc-gui
```

Run the command-line calculator:

```powershell
cargo run -p graphcalc-cli
```

Run the full test suite:

```powershell
cargo test --workspace
```

## Expression Syntax

Supported examples:

```text
2 + 3*4
2pi
2(x + 1)
3sin(x)
(x + 1)(x - 1)
sin(pi/2)
sqrt(9)
x^2 - 5*x + 6
a = 5
f(x) = x^2 + a
f(3)
```

Operators:

| Operator | Meaning |
|---|---|
| `+` | addition |
| `-` | subtraction or unary negation |
| `*` | multiplication |
| `/` | division |
| `%`, `mod` | remainder |
| `^` | exponentiation |
| `!` | factorial |

Constants:

| Name | Meaning |
|---|---|
| `pi` | pi |
| `e` | Euler's number |
| `tau` | 2*pi |
| `phi` | golden ratio |
| `Ans` | last numeric answer |

Common functions:

```text
sin cos tan asin acos atan
sinh cosh tanh
ln log exp sqrt cbrt abs
factorial gcd lcm floor ceil round
min max pow random
```

## Numerical Library

The `graphcalc-numerics` crate exposes reusable `f64` numerical routines. All
methods return a `Result` and reject invalid options or non-finite evaluations.
Use a `try_*` variant when the callback itself can fail and its error should be
preserved.

```rust
use graphcalc_numerics::{
    brent_minimize, find_all_roots, romberg, OptimizationOptions,
    QuadratureOptions, RootScanOptions,
};

# fn main() -> Result<(), Box<dyn std::error::Error>> {
let area = romberg(|x| x.sin(), 0.0, std::f64::consts::PI, QuadratureOptions::default())?;
assert!((area.value - 2.0).abs() < 1e-9);

let minimum = brent_minimize(
    |x| (x - 2.0).powi(2),
    -1.0,
    5.0,
    OptimizationOptions::default(),
)?;
assert!((minimum.location - 2.0).abs() < 1e-8);

let roots = find_all_roots(
    |x| (x - 1.0) * (x - 2.0),
    0.0,
    3.0,
    RootScanOptions::default(),
)?;
assert_eq!(roots.roots.len(), 2);
# Ok(())
# }
```

### Optimization

- `golden_section_search` and `brent_minimize` locate a bounded minimum or
  maximum selected with `OptimizationGoal`.
- `newton_minimize` uses supplied first and second derivatives; `gradient_descent_1d`
  uses a supplied first derivative.
- `find_all_extrema` scans a bounded interval for local extrema.
- Configure single searches with `OptimizationOptions` and bounded scans with
  `ExtremaScanOptions`. Results report the coordinate, function value, and
  iteration/evaluation metadata as appropriate.

### Numerical Integration

- `trapezoid` and `simpson` provide composite fixed-panel integration.
- `adaptive_simpson`, `gauss_legendre`, and `romberg` provide adaptive or
  extrapolated integration. `romberg` successively refines trapezoid estimates
  and uses Richardson extrapolation.
- Use `QuadratureOptions` to select error tolerances and work limits. A
  `QuadratureResult` includes the value, estimated error, and evaluation count.

### Root Finding and Scanning

- `newton_raphson`, `secant`, `bisection`, and `brent` solve individual scalar
  equations. Bracketing algorithms require a continuous sign-changing interval.
- `find_all_roots` scans a finite interval using `RootScanOptions`. Its adaptive
  subdivision also explores same-sign and exact-root-adjacent intervals, which
  helps find close roots and roots with even multiplicity.
- `RootScanResult` keeps roots distinct and ordered, and reports detected
  `Pole`, `Jump`, and `Undefined` discontinuities separately. Scanning remains
  heuristic, so increase `samples` or `max_subdivision_depth` for highly
  oscillatory functions.

## GUI Usage

Start:

```powershell
cargo run -p graphcalc-gui
```

Main controls:

- Enter an expression in the left input box.
- Press `Eval` to evaluate numerically.
- Press `Plot` to add the expression as a graph of `x`.
- Open the `CAS` panel for simplify, expand, differentiate, integrate, integrate numerically, collect, factor, exact solve, Newton-Raphson, secant, bisection, Brent, bounded all-roots search, limit, and series operations.
- Open the `Geometry` panel for measurements, intersections, and tangents. Successful operations are drawn on the coordinate plot.
- Use mouse drag and scroll on the graph to pan and zoom.
- Edit viewport bounds manually in the left panel.
- Toggle roots, crosshair, and derivative display.
- Use the integral fields `a` and `b`, then press `Integrate`.

Graph examples:

```text
sin(x)
cos(x)
x^2 - 5*x + 6
1/x
exp(-x^2)
```

Current GUI limitation:

- CAS integration is available in the sidebar, but remains limited to the symbolic subset described below.
- All-roots search is bounded and sample-based. Adaptive subdivision improves detection of closely spaced and even-multiplicity roots, but rapidly oscillating functions may still require a denser scan or a higher subdivision depth. Detected poles, jumps, and undefined regions are reported separately rather than treated as roots.
- Geometry currently provides operation-based construction and visualization; persistent geometry scenes and drag-to-create tools are not implemented yet.

## CLI Usage

Start:

```powershell
cargo run -p graphcalc-cli
```

General commands:

| Command | Meaning |
|---|---|
| `:help` | show command help |
| `:vars` | show variables |
| `:funcs` | show user-defined functions |
| `:rad` | use radians |
| `:deg` | use degrees |
| `:grad` | use gradians |
| `:quit` or `:q` | exit |

Numeric examples:

```text
2pi
sin(pi/2)
a = 5
f(x) = x^2 + a
f(3)
```

## CAS Commands

CAS commands use this form:

```text
cas <operation> ...
```

Supported commands:

| Command | Example |
|---|---|
| `cas simplify <expr>` | `cas simplify x + 0` |
| `cas expand <expr>` | `cas expand (x + 1)(x - 1)` |
| `cas diff <var> <expr>` | `cas diff x x^3 + sin(x)` |
| `cas integrate <var> <expr>` | `cas integrate x 3*x^2 + cos(x)` |
| `cas integrate-advanced <var> <expr>` | `cas integrate-advanced x sin(2*x)` |
| `cas integrate-num <var> <start> <end> <expr>` | `cas integrate-num x 0 1 exp(-x^2)` |
| `cas collect <var> <expr>` | `cas collect x x + x^2 + 2*x` |
| `cas factor <var> <expr>` | `cas factor x x^2 - 5*x + 6` |
| `cas solve <var> <expr>` | `cas solve x x^2 - 5*x + 6` |
| `cas solve-newton <var> <guess> <expr>` | `cas solve-newton x 1 cos(x) - x` |
| `cas solve-secant <var> <first> <second> <expr>` | `cas solve-secant x 0 1 cos(x) - x` |
| `cas solve-bisection <var> <left> <right> <expr>` | `cas solve-bisection x 0 1 exp(x) - 2` |
| `cas solve-brent <var> <left> <right> <expr>` | `cas solve-brent x 0 1 exp(x) - 2` |
| `cas solve-all <var> <left> <right> <samples> <expr>` | `cas solve-all x -7 7 2001 sin(x)` |
| `cas limit <var> <point> <expr>` | `cas limit x 2 x^2 + 1` |
| `cas series <var> <about> <order> <expr>` | `cas series x 0 3 exp(x)` |

Expected outputs:

```text
cas diff x x^3 + sin(x)
3*x^2 + cos(x)

cas solve x x^2 - 5*x + 6
2, 3

cas expand (x + 1)(x - 1)
x^2 - 1

cas solve x x^3 - 8
2

cas integrate-advanced x sin(2*x)
-0.5*cos(2*x)

cas solve-newton x 1 cos(x) - x
root = 0.739085133215
residual = 0
iterations = 4

cas solve-secant x 0 1 cos(x) - x
root = 0.739085133215
residual = 0
iterations = 5

cas solve-bisection x 0 1 exp(x) - 2
root = 0.693147180602
residual = 8.401812578995e-11
iterations = 29

cas solve-brent x 0 1 exp(x) - 2
root = 0.69314718056
residual = 0
iterations = 7

cas solve-all x -4 4 801 sin(x)
root[0] = -3.14159265359
root[1] = 0
root[2] = 3.14159265359
samples = 801
skipped samples = 0

cas integrate-num x 0 1 exp(-x^2)
integral = 0.7468241328
estimated error = 5.2e-13
evaluations = 147
subdivisions = 3
```

CAS Integration Techniques (NEW):

- **U-Substitution**: Automatic detection of composite functions like sin(2x), e^(x²), etc.
- **Integration by Parts**: Handles products of polynomials with trigonometric or exponential functions.
- **Partial Fractions**: Foundation for rational function integration (simple linear denominators).
- **Basic Rule-Based Integration**: Fundamental antiderivatives for common functions.

CAS Equation Solving (NEW):

- **Linear Equations**: ax + b = 0
- **Quadratic Equations**: ax² + bx + c = 0
- **Cubic Equations**: ax³ + bx² + cx + d = 0 (via Cardano's formula)
- **Quartic Equations**: ax⁴ + bx³ + cx² + dx + e = 0 (via Ferrari's method)
- **Rational Equations**: Clears denominators then solves the resulting polynomial
- **Radical Equations**: √(expr) = n (with solution verification to detect extraneous roots)

CAS limitations:

- Symbolic solving is now implemented for polynomials up to degree 4.
- Integration uses advanced rules (u-substitution, by-parts, partial fractions) with fallback to basic.
- Newton-Raphson uses a symbolic derivative when available and a numerical derivative fallback; it depends on a suitable initial guess.
- Secant needs two distinct estimates and is not bracketed, so it can diverge or encounter an identical-value denominator.
- Bisection and Brent require finite endpoints, a sign-changing interval, and continuity over that interval.
- `solve-all` is a bounded numerical scan. It refines sign changes with Brent and checks local quadratic candidates for repeated roots, but cannot prove that no unsampled root or discontinuity remains.
- Degree 5+ expressions can use `solve-all` for approximate real roots, but exact symbolic solving remains limited to degree 4.
- Limits use direct substitution and reject obvious division by zero.
- Symbolic expressions are separate from numeric evaluation by design.

Numerical Root Finding:

- `graphcalc-numerics` provides reusable Newton-Raphson, secant, bisection, Brent, and bounded all-roots scan algorithms.
- Every successful result includes the estimate, signed residual, and iteration count.
- Multi-root scans return distinct roots in ascending order and report grid samples skipped for undefined or non-finite values.
- Invalid inputs, non-finite evaluations, zero derivatives, secant denominator failures, unbracketed intervals, and non-convergence are reported explicitly.

## Geometry Commands

Geometry commands use this form:

```text
geom <operation> ...
```

Supported commands:

| Command | Example |
|---|---|
| `geom distance x1 y1 x2 y2` | `geom distance 0 0 3 4` |
| `geom midpoint x1 y1 x2 y2` | `geom midpoint 0 0 2 4` |
| `geom line-intersection x1 y1 x2 y2 x3 y3 x4 y4` | `geom line-intersection 0 0 1 1 0 1 1 0` |
| `geom circle-intersection x1 y1 r1 x2 y2 r2` | `geom circle-intersection 0 0 1 1 0 1` |

Expected outputs:

```text
geom distance 0 0 3 4
5

geom midpoint 0 0 2 4
(1, 2)

geom line-intersection 0 0 1 1 0 1 1 0
(0.5, 0.5)
```

Geometry library capabilities also include:

- `Point`
- `Vector`
- `Line`
- `Segment`
- `Ray`
- `Circle`
- `Polygon`
- line-circle intersections
- circle-circle intersections
- tangent points from point to circle
- translation, rotation, scaling, and reflection transforms
- dynamic `GeometryScene` with dependent points

## Project Layout

```text
crates/ast        expression tree types
crates/lexer      tokenizer
crates/parser     parser with implicit multiplication
crates/evaluator  numeric evaluator
crates/cas        symbolic math
crates/graph      graph sampling and analysis
crates/geometry   geometry primitives and algorithms
crates/cli        command-line interface
crates/gui        desktop GUI
```

## Development Commands

Format code:

```powershell
cargo fmt
```

Run tests:

```powershell
cargo test --workspace
```

Check compile errors quickly:

```powershell
cargo check --workspace
```

## Current Status

Implemented:

- modular Cargo workspace
- expression lexer, parser, AST
- numeric calculator
- GUI graphing
- GUI CAS workspace
- GUI geometry workspace
- CLI REPL
- symbolic CAS foundation
- geometry foundation
- tests and doctests for core modules
- **full symbolic integration (NEW)**
  - U-substitution for composite functions
  - Integration by parts for products
  - Partial fraction decomposition (foundation)
- **full equation solving (NEW)**
  - Polynomial solving: degree 1-4 (Cardano & Ferrari formulas)
  - Rational equations (denominator clearing)
  - Radical equations (with solution verification)
- **exact numeric foundations (NEW)**
  - Arbitrary-precision rational coefficients in the symbolic CAS
  - Rational and decimal literal suffix support in the numeric parser
- **numerical root finding (NEW)**
  - Newton-Raphson with symbolic derivative and numerical-derivative fallback
  - Secant, bisection, and safeguarded Brent methods
  - Bounded all-roots discovery with sign-change refinement and repeated-root candidates
  - Shared convergence diagnostics and explicit failure errors
  - CLI and GUI entry points for transcendental equations

Not yet complete:

- full Risch-style integrator (advanced symbolic integration)
- numerical integration and optimization methods
- adaptive multi-root discovery for closely spaced, discontinuous, or rapidly oscillating expressions
- spreadsheet, notebook, plugin, physics, chemistry, and units modules
- export formats such as SVG, PNG, PDF, LaTeX

## Next Development Direction

Development will proceed in small, testable increments. The priority is to make
the existing calculator, graphing, and CAS layers reliable before adding large
new product areas.

1. **Complete exact numeric integration**
   - Use one consistent numeric contract across lexer, parser, evaluator, and CAS.
   - Define conversion and display rules for integers, rationals, decimals, and
     floating-point values.
   - Add property tests for arithmetic, parsing, simplification, and formatting.

2. **Extend numerical methods**
   - Newton-Raphson, secant, bisection, Brent, and bounded root scans are implemented.
   - Add numerical integration and optimization on top of the same diagnostic result model.
   - Improve root scans with adaptive subdivision and explicit discontinuity classification.

3. **Strengthen graph and CAS integration**
   - Share sampling, root-finding, derivative, and integral results between the
     graph and CAS layers.
   - Add domain-aware handling for discontinuities, poles, and unsupported
     symbolic forms.
   - Improve GUI feedback for approximate versus exact results.

4. **Build linear algebra foundations**
   - Add matrices and vectors in a separate crate with determinant, inverse,
     Gaussian elimination, rank, and linear-system solving.
   - Add focused unit, property, and numerical-stability tests before GUI work.

5. **Expand user workflows**
   - Add workspace persistence and import/export first.
   - Then implement notebook and spreadsheet capabilities on top of stable
     expression, numeric, graph, and geometry APIs.

Each phase must keep `cargo fmt`, `cargo test --workspace`, and
`cargo clippy --workspace --all-targets -- -D warnings` passing. New public APIs require
documentation and tests; unsupported mathematical cases must produce explicit
errors.
