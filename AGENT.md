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

Integrate (basic)

Limit

Series

Equation solving

Represent symbolic expressions separately from numerical values.

Never mix symbolic and numeric evaluation internally.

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

Implement

Newton

Bisection

Secant

Brent

Interpolation

Least Squares

Polynomial fitting

Numerical differentiation

Numerical integration

Root finding

Optimization

Future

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

# Long-Term Vision

GraphCalc should evolve into a professional mathematical platform suitable for education, engineering, and scientific computing.

Every new feature should fit naturally into the existing architecture without requiring major rewrites.

The codebase should remain clean, modular, well-tested, and approachable for open-source contributors.

