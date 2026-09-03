use std::io::{self, Write};
use std::process::ExitCode;

use graphcalc_cas::{
    QuadratureOptions, RootFindingOptions, RootResult, RootScanOptions, RootScanResult,
    SymbolicExpr, collect_polynomial, differentiate, expand, factor_polynomial, integrate_advanced,
    integrate_basic, integrate_numerical, limit, simplify, solve_equation_all_roots,
    solve_equation_bisection, solve_equation_brent, solve_equation_newton_raphson,
    solve_equation_secant, solve_polynomial_zero, taylor_series,
};
use graphcalc_evaluator::{
    AngleMode, DisplayMode, EvalContext, format_eval_output, format_number,
    format_numeric_with_mode,
};
use graphcalc_geometry::{
    Circle, Line, Point, circle_circle_intersections, line_line_intersection,
};
use graphcalc_parser::parse_expression;

fn main() -> ExitCode {
    let mut context = EvalContext::new();
    println!("GraphCalc CLI");
    println!("Type expressions, assignments, f(x)=... definitions, :help, or :quit.");

    loop {
        print!("graphcalc> ");
        if io::stdout().flush().is_err() {
            return ExitCode::FAILURE;
        }

        let mut input = String::new();
        match io::stdin().read_line(&mut input) {
            Ok(0) => return ExitCode::SUCCESS,
            Ok(_) => {}
            Err(error) => {
                eprintln!("read error: {error}");
                return ExitCode::FAILURE;
            }
        }

        let input = input.trim();
        if input.is_empty() {
            continue;
        }

        match input {
            ":quit" | ":q" | "exit" => return ExitCode::SUCCESS,
            ":help" => print_help(),
            ":vars" => print_variables(&context),
            ":funcs" => print_functions(&context),
            ":rad" => {
                context.set_angle_mode(AngleMode::Radian);
                println!("angle mode: radians");
            }
            ":deg" => {
                context.set_angle_mode(AngleMode::Degree);
                println!("angle mode: degrees");
            }
            ":grad" => {
                context.set_angle_mode(AngleMode::Gradian);
                println!("angle mode: gradians");
            }
            ":frac" => {
                context.set_display_mode(DisplayMode::Fraction);
                println!("display mode: fraction");
            }
            ":dec" => {
                context.set_display_mode(DisplayMode::Decimal);
                println!("display mode: decimal");
            }
            expression => {
                if let Some(command) = expression.strip_prefix("cas ") {
                    handle_cas_command(command);
                } else if let Some(command) = expression.strip_prefix("geom ") {
                    handle_geometry_command(command);
                } else {
                    match parse_expression(expression) {
                        Ok(expr) => match context.evaluate(&expr) {
                            Ok(output) => {
                                println!("{}", format_eval_output(&output, context.display_mode()));
                            }
                            Err(error) => eprintln!("error: {error}"),
                        },
                        Err(error) => eprintln!("parse error: {error}"),
                    }
                }
            }
        }
    }
}

fn print_help() {
    println!("Commands:");
    println!("  :rad, :deg, :grad   set angle mode");
    println!("  :frac, :dec         set fraction/decimal display");
    println!("  :vars               show variables");
    println!("  :funcs              show user functions");
    println!("  cas simplify <expr>");
    println!("  cas expand <expr>");
    println!("  cas diff <var> <expr>");
    println!("  cas integrate <var> <expr>");
    println!("  cas integrate-advanced <var> <expr>");
    println!("  cas integrate-num <var> <start> <end> <expr>");
    println!("  cas collect <var> <expr>");
    println!("  cas factor <var> <expr>");
    println!("  cas solve <var> <expr>");
    println!("  cas solve-newton <var> <guess> <expr>");
    println!("  cas solve-secant <var> <first> <second> <expr>");
    println!("  cas solve-bisection <var> <left> <right> <expr>");
    println!("  cas solve-brent <var> <left> <right> <expr>");
    println!("  cas solve-all <var> <left> <right> <samples> <expr>");
    println!("  cas limit <var> <point> <expr>");
    println!("  cas series <var> <about> <order> <expr>");
    println!("  geom distance x1 y1 x2 y2");
    println!("  geom line-intersection x1 y1 x2 y2 x3 y3 x4 y4");
    println!("  geom circle-intersection x1 y1 r1 x2 y2 r2");
    println!("  :quit               exit");
    println!("Examples:");
    println!("  2pi");
    println!("  sin(pi/2)");
    println!("  a = 5");
    println!("  f(x) = x^2 + a");
    println!("  f(3)");
    println!("  cas diff x x^3 + sin(x)");
    println!("  cas integrate-advanced x sin(2*x)");
    println!("  cas integrate-num x 0 1 exp(-x^2)");
    println!("  cas solve-newton x 1 cos(x) - x");
    println!("  cas solve-secant x 0 1 cos(x) - x");
    println!("  cas solve-bisection x 0 1 exp(x) - 2");
    println!("  cas solve-brent x 0 1 exp(x) - 2");
    println!("  cas solve-all x -7 7 2001 sin(x)");
    println!("  geom distance 0 0 3 4");
}

fn print_variables(context: &EvalContext) {
    let mut variables: Vec<_> = context.variables().iter().collect();
    variables.sort_by_key(|(name, _)| *name);
    for (name, value) in variables {
        println!(
            "{name} = {}",
            format_numeric_with_mode(value, context.display_mode())
        );
    }
}

fn print_functions(context: &EvalContext) {
    let mut functions: Vec<_> = context.functions().iter().collect();
    functions.sort_by_key(|(name, _)| *name);
    for (name, function) in functions {
        println!("{name}/{}", function.parameters.len());
    }
}

fn handle_cas_command(command: &str) {
    let Some((operation, rest)) = command.trim().split_once(' ') else {
        eprintln!("cas error: missing operation or expression");
        return;
    };

    if operation == "solve-newton" {
        handle_newton_command(rest);
        return;
    }
    if operation == "solve-bisection" {
        handle_bisection_command(rest);
        return;
    }
    if operation == "solve-secant" {
        handle_secant_command(rest);
        return;
    }
    if operation == "solve-brent" {
        handle_brent_command(rest);
        return;
    }
    if operation == "solve-all" {
        handle_all_roots_command(rest);
        return;
    }
    if operation == "integrate-num" || operation == "nint" {
        handle_integrate_num_command(rest);
        return;
    }

    let result = match operation {
        "simplify" => parse_symbolic(rest).map(|expr| simplify(&expr)),
        "expand" => parse_symbolic(rest).map(|expr| expand(&expr)),
        "diff" => with_variable_and_expr(rest, |variable, expr| differentiate(&expr, variable)),
        "integrate" => {
            with_variable_and_expr(rest, |variable, expr| integrate_basic(&expr, variable))
        }
        "integrate-advanced" => {
            with_variable_and_expr(rest, |variable, expr| integrate_advanced(&expr, variable))
        }
        "collect" => {
            with_variable_and_expr(rest, |variable, expr| collect_polynomial(&expr, variable))
        }
        "factor" => {
            with_variable_and_expr(rest, |variable, expr| factor_polynomial(&expr, variable))
        }
        "solve" => {
            let roots = with_variable_and_expr(rest, |variable, expr| {
                solve_polynomial_zero(&expr, variable)
            });
            match roots {
                Ok(values) => {
                    println!(
                        "{}",
                        values
                            .iter()
                            .map(|value| format_number(*value))
                            .collect::<Vec<_>>()
                            .join(", ")
                    );
                    return;
                }
                Err(error) => {
                    eprintln!("cas error: {error}");
                    return;
                }
            }
        }
        "limit" => {
            let Some((variable, rest)) = rest.trim().split_once(' ') else {
                eprintln!("cas error: expected `cas limit <var> <point> <expr>`");
                return;
            };
            let Some((point, expr_source)) = rest.trim().split_once(' ') else {
                eprintln!("cas error: expected `cas limit <var> <point> <expr>`");
                return;
            };
            match parse_symbolic(point) {
                Ok(point) => {
                    parse_symbolic(expr_source).and_then(|expr| limit(&expr, variable, &point))
                }
                Err(error) => {
                    eprintln!("cas error: invalid limit point: {error}");
                    return;
                }
            }
        }
        "series" => {
            let mut parts = rest.trim().splitn(4, ' ');
            let Some(variable) = parts.next() else {
                eprintln!("cas error: expected `cas series <var> <about> <order> <expr>`");
                return;
            };
            let Some(about) = parts.next() else {
                eprintln!("cas error: expected `cas series <var> <about> <order> <expr>`");
                return;
            };
            let Some(order) = parts.next() else {
                eprintln!("cas error: expected `cas series <var> <about> <order> <expr>`");
                return;
            };
            let Some(expr_source) = parts.next() else {
                eprintln!("cas error: expected `cas series <var> <about> <order> <expr>`");
                return;
            };
            let about = match parse_symbolic(about) {
                Ok(value) => value,
                Err(error) => {
                    eprintln!("cas error: invalid series center: {error}");
                    return;
                }
            };
            let order = match order.parse::<usize>() {
                Ok(value) => value,
                Err(error) => {
                    eprintln!("cas error: invalid series order: {error}");
                    return;
                }
            };
            parse_symbolic(expr_source)
                .and_then(|expr| taylor_series(&expr, variable, &about, order))
        }
        _ => {
            eprintln!("cas error: unknown operation `{operation}`");
            return;
        }
    };

    match result {
        Ok(expr) => println!("{expr}"),
        Err(error) => eprintln!("cas error: {error}"),
    }
}

fn with_variable_and_expr<T>(
    input: &str,
    operation: impl FnOnce(&str, SymbolicExpr) -> Result<T, graphcalc_cas::CasError>,
) -> Result<T, graphcalc_cas::CasError> {
    let Some((variable, expr_source)) = input.trim().split_once(' ') else {
        return Err(graphcalc_cas::CasError::UnsupportedOperation(
            "expected `<variable> <expression>`".to_owned(),
        ));
    };
    parse_symbolic(expr_source).and_then(|expr| operation(variable, expr))
}

fn handle_newton_command(input: &str) {
    let Some((variable, rest)) = take_token(input) else {
        eprintln!("cas error: expected `cas solve-newton <var> <guess> <expr>`");
        return;
    };
    let Some((guess, expr_source)) = take_token(rest) else {
        eprintln!("cas error: expected `cas solve-newton <var> <guess> <expr>`");
        return;
    };
    let guess = match guess.parse::<f64>() {
        Ok(value) => value,
        Err(error) => {
            eprintln!("cas error: invalid Newton-Raphson initial guess: {error}");
            return;
        }
    };

    let result = parse_symbolic(expr_source).and_then(|expr| {
        solve_equation_newton_raphson(&expr, variable, guess, RootFindingOptions::default())
    });
    print_root_result(result);
}

fn handle_bisection_command(input: &str) {
    let Some((variable, rest)) = take_token(input) else {
        eprintln!("cas error: expected `cas solve-bisection <var> <left> <right> <expr>`");
        return;
    };
    let Some((left, rest)) = take_token(rest) else {
        eprintln!("cas error: expected `cas solve-bisection <var> <left> <right> <expr>`");
        return;
    };
    let Some((right, expr_source)) = take_token(rest) else {
        eprintln!("cas error: expected `cas solve-bisection <var> <left> <right> <expr>`");
        return;
    };
    let left = match left.parse::<f64>() {
        Ok(value) => value,
        Err(error) => {
            eprintln!("cas error: invalid bisection left endpoint: {error}");
            return;
        }
    };
    let right = match right.parse::<f64>() {
        Ok(value) => value,
        Err(error) => {
            eprintln!("cas error: invalid bisection right endpoint: {error}");
            return;
        }
    };

    let result = parse_symbolic(expr_source).and_then(|expr| {
        solve_equation_bisection(&expr, variable, left, right, RootFindingOptions::default())
    });
    print_root_result(result);
}

fn handle_secant_command(input: &str) {
    let Some((variable, rest)) = take_token(input) else {
        eprintln!("cas error: expected `cas solve-secant <var> <first> <second> <expr>`");
        return;
    };
    let Some((first, rest)) = take_token(rest) else {
        eprintln!("cas error: expected `cas solve-secant <var> <first> <second> <expr>`");
        return;
    };
    let Some((second, expr_source)) = take_token(rest) else {
        eprintln!("cas error: expected `cas solve-secant <var> <first> <second> <expr>`");
        return;
    };
    let first = match first.parse::<f64>() {
        Ok(value) => value,
        Err(error) => {
            eprintln!("cas error: invalid first secant estimate: {error}");
            return;
        }
    };
    let second = match second.parse::<f64>() {
        Ok(value) => value,
        Err(error) => {
            eprintln!("cas error: invalid second secant estimate: {error}");
            return;
        }
    };

    let result = parse_symbolic(expr_source).and_then(|expr| {
        solve_equation_secant(
            &expr,
            variable,
            first,
            second,
            RootFindingOptions::default(),
        )
    });
    print_root_result(result);
}

fn handle_brent_command(input: &str) {
    let Some((variable, rest)) = take_token(input) else {
        eprintln!("cas error: expected `cas solve-brent <var> <left> <right> <expr>`");
        return;
    };
    let Some((left, rest)) = take_token(rest) else {
        eprintln!("cas error: expected `cas solve-brent <var> <left> <right> <expr>`");
        return;
    };
    let Some((right, expr_source)) = take_token(rest) else {
        eprintln!("cas error: expected `cas solve-brent <var> <left> <right> <expr>`");
        return;
    };
    let left = match left.parse::<f64>() {
        Ok(value) => value,
        Err(error) => {
            eprintln!("cas error: invalid Brent left endpoint: {error}");
            return;
        }
    };
    let right = match right.parse::<f64>() {
        Ok(value) => value,
        Err(error) => {
            eprintln!("cas error: invalid Brent right endpoint: {error}");
            return;
        }
    };

    let result = parse_symbolic(expr_source).and_then(|expr| {
        solve_equation_brent(&expr, variable, left, right, RootFindingOptions::default())
    });
    print_root_result(result);
}

fn handle_all_roots_command(input: &str) {
    let Some((variable, rest)) = take_token(input) else {
        eprintln!("cas error: expected `cas solve-all <var> <left> <right> <samples> <expr>`");
        return;
    };
    let Some((left, rest)) = take_token(rest) else {
        eprintln!("cas error: expected `cas solve-all <var> <left> <right> <samples> <expr>`");
        return;
    };
    let Some((right, rest)) = take_token(rest) else {
        eprintln!("cas error: expected `cas solve-all <var> <left> <right> <samples> <expr>`");
        return;
    };
    let Some((samples, expr_source)) = take_token(rest) else {
        eprintln!("cas error: expected `cas solve-all <var> <left> <right> <samples> <expr>`");
        return;
    };
    let left = match left.parse::<f64>() {
        Ok(value) => value,
        Err(error) => {
            eprintln!("cas error: invalid root-scan left endpoint: {error}");
            return;
        }
    };
    let right = match right.parse::<f64>() {
        Ok(value) => value,
        Err(error) => {
            eprintln!("cas error: invalid root-scan right endpoint: {error}");
            return;
        }
    };
    let samples = match samples.parse::<usize>() {
        Ok(value) => value,
        Err(error) => {
            eprintln!("cas error: invalid root-scan sample count: {error}");
            return;
        }
    };

    let result = parse_symbolic(expr_source).and_then(|expr| {
        solve_equation_all_roots(
            &expr,
            variable,
            left,
            right,
            RootScanOptions {
                samples,
                ..RootScanOptions::default()
            },
        )
    });
    print_root_scan_result(result);
}

fn handle_integrate_num_command(input: &str) {
    let Some((variable, rest)) = take_token(input) else {
        eprintln!("cas error: expected `cas integrate-num <var> <start> <end> <expr>`");
        return;
    };
    let Some((start, rest)) = take_token(rest) else {
        eprintln!("cas error: expected `cas integrate-num <var> <start> <end> <expr>`");
        return;
    };
    let Some((end, expr_source)) = take_token(rest) else {
        eprintln!("cas error: expected `cas integrate-num <var> <start> <end> <expr>`");
        return;
    };
    let start = match start.parse::<f64>() {
        Ok(value) => value,
        Err(error) => {
            eprintln!("cas error: invalid integration start: {error}");
            return;
        }
    };
    let end = match end.parse::<f64>() {
        Ok(value) => value,
        Err(error) => {
            eprintln!("cas error: invalid integration end: {error}");
            return;
        }
    };

    let result = parse_symbolic(expr_source).and_then(|expr| {
        integrate_numerical(&expr, variable, start, end, QuadratureOptions::default())
    });

    match result {
        Ok(quad) => {
            println!("integral = {}", format_number(quad.value));
            println!("estimated error = {:e}", quad.estimated_error);
            println!("evaluations = {}", quad.evaluations);
            println!("subdivisions = {}", quad.subdivisions);
        }
        Err(error) => eprintln!("cas error: {error}"),
    }
}

fn print_root_result(result: Result<RootResult, graphcalc_cas::CasError>) {
    match result {
        Ok(result) => {
            println!("root = {}", format_number(result.root));
            println!("residual = {}", format_number(result.residual));
            println!("iterations = {}", result.iterations);
        }
        Err(error) => eprintln!("cas error: {error}"),
    }
}

fn print_root_scan_result(result: Result<RootScanResult, graphcalc_cas::CasError>) {
    match result {
        Ok(result) => {
            if result.roots.is_empty() {
                println!("roots = none");
            } else {
                for (index, root) in result.roots.iter().enumerate() {
                    println!("root[{index}] = {}", format_number(root.root));
                    println!("residual[{index}] = {}", format_number(root.residual));
                    println!("iterations[{index}] = {}", root.iterations);
                }
            }
            println!("samples = {}", result.samples);
            println!("skipped samples = {}", result.skipped_samples);
        }
        Err(error) => eprintln!("cas error: {error}"),
    }
}

fn take_token(input: &str) -> Option<(&str, &str)> {
    let input = input.trim_start();
    if input.is_empty() {
        return None;
    }
    let Some(index) = input.find(|character: char| character.is_whitespace()) else {
        return Some((input, ""));
    };
    let (token, rest) = input.split_at(index);
    Some((token, rest.trim_start()))
}

fn parse_symbolic(source: &str) -> Result<SymbolicExpr, graphcalc_cas::CasError> {
    let parsed = parse_expression(source).map_err(|error| {
        graphcalc_cas::CasError::UnsupportedExpression(format!("parse error: {error}"))
    })?;
    SymbolicExpr::try_from(&parsed)
}

fn handle_geometry_command(command: &str) {
    let parts = command.split_whitespace().collect::<Vec<_>>();
    let Some(operation) = parts.first() else {
        eprintln!("geometry error: missing operation");
        return;
    };

    match *operation {
        "distance" => match parse_numbers(&parts[1..], 4) {
            Ok(values) => {
                let a = Point::new(values[0], values[1]);
                let b = Point::new(values[2], values[3]);
                println!("{}", format_number(a.distance_to(b)));
            }
            Err(error) => eprintln!("geometry error: {error}"),
        },
        "midpoint" => match parse_numbers(&parts[1..], 4) {
            Ok(values) => {
                let a = Point::new(values[0], values[1]);
                let b = Point::new(values[2], values[3]);
                println!("{}", format_point(a.midpoint(b)));
            }
            Err(error) => eprintln!("geometry error: {error}"),
        },
        "line-intersection" => match parse_numbers(&parts[1..], 8) {
            Ok(values) => {
                let first = Line::from_points(
                    Point::new(values[0], values[1]),
                    Point::new(values[2], values[3]),
                );
                let second = Line::from_points(
                    Point::new(values[4], values[5]),
                    Point::new(values[6], values[7]),
                );
                match first
                    .and_then(|first| second.map(|second| (first, second)))
                    .and_then(|(first, second)| line_line_intersection(first, second))
                {
                    Ok(point) => println!("{}", format_point(point)),
                    Err(error) => eprintln!("geometry error: {error}"),
                }
            }
            Err(error) => eprintln!("geometry error: {error}"),
        },
        "circle-intersection" => match parse_numbers(&parts[1..], 6) {
            Ok(values) => {
                let first = Circle::new(Point::new(values[0], values[1]), values[2]);
                let second = Circle::new(Point::new(values[3], values[4]), values[5]);
                match first.and_then(|first| second.map(|second| (first, second))) {
                    Ok((first, second)) => {
                        let points = circle_circle_intersections(first, second);
                        if points.is_empty() {
                            println!("none");
                        } else {
                            println!(
                                "{}",
                                points
                                    .into_iter()
                                    .map(format_point)
                                    .collect::<Vec<_>>()
                                    .join("; ")
                            );
                        }
                    }
                    Err(error) => eprintln!("geometry error: {error}"),
                }
            }
            Err(error) => eprintln!("geometry error: {error}"),
        },
        _ => eprintln!("geometry error: unknown operation `{operation}`"),
    }
}

fn parse_numbers(parts: &[&str], expected: usize) -> Result<Vec<f64>, String> {
    if parts.len() != expected {
        return Err(format!(
            "expected {expected} numbers, found {}",
            parts.len()
        ));
    }

    parts
        .iter()
        .map(|part| {
            part.parse::<f64>()
                .map_err(|error| format!("invalid number `{part}`: {error}"))
        })
        .collect()
}

fn format_point(point: Point) -> String {
    format!("({}, {})", format_number(point.x), format_number(point.y))
}
