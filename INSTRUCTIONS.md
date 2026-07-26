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

## GUI Usage

Start:

```powershell
cargo run -p graphcalc-gui
```

Main controls:

- Enter an expression in the left input box.
- Press `Eval` to evaluate numerically.
- Press `Plot` to add the expression as a graph of `x`.
- Open the `CAS` panel for simplify, expand, differentiate, integrate, collect, factor, solve, limit, and series operations.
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
| `cas collect <var> <expr>` | `cas collect x x + x^2 + 2*x` |
| `cas factor <var> <expr>` | `cas factor x x^2 - 5*x + 6` |
| `cas solve <var> <expr>` | `cas solve x x^2 - 5*x + 6` |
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
```

CAS limitations:

- Symbolic solving is currently implemented for linear and quadratic polynomials.
- Integration is basic rule-based integration, not a full Risch-style integrator.
- Limits use direct substitution and reject obvious division by zero.
- Symbolic expressions are separate from numeric evaluation by design.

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

Not yet complete:

- full symbolic integration
- full equation solving
- exact rational/big-number arithmetic
- spreadsheet, notebook, plugin, physics, chemistry, and units modules
- export formats such as SVG, PNG, PDF, LaTeX
