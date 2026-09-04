//! Parser for GraphCalc expressions.
//!
//! Parsing is intentionally separate from evaluation. The parser builds an AST
//! and leaves constants, variables, and functions to later layers.

use std::collections::HashSet;

use graphcalc_ast::{AssignmentTarget, BinaryOp, Expr, UnaryOp};
use graphcalc_lexer::{LexError, Token, TokenKind, lex};
use graphcalc_numerics::{LiteralParseError, NumericLiteral};
use thiserror::Error;

const ADD_LBP: u8 = 10;
const ADD_RBP: u8 = 11;
const MUL_LBP: u8 = 20;
const MUL_RBP: u8 = 21;
const PREFIX_RBP: u8 = 25;
const POW_LBP: u8 = 30;
const POW_RBP: u8 = 30;
const FACTORIAL_LBP: u8 = 40;

/// Error returned when source text cannot be parsed as an expression.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum ParseError {
    /// Lexical error.
    #[error(transparent)]
    Lex(#[from] LexError),
    /// The source contained no expression.
    #[error("empty expression")]
    EmptyExpression,
    /// The parser reached the end of input unexpectedly.
    #[error("expected {expected}, found end of input")]
    UnexpectedEnd {
        /// Expected syntactic item.
        expected: String,
    },
    /// The parser found a token that is not valid in the current position.
    #[error("expected {expected}, found {found} at character {position}")]
    UnexpectedToken {
        /// Expected syntactic item.
        expected: String,
        /// Token description.
        found: String,
        /// Character offset.
        position: usize,
    },
    /// The left-hand side of an assignment is not a variable or function signature.
    #[error("invalid assignment target")]
    InvalidAssignmentTarget,
    /// A function definition repeated a parameter name.
    #[error("duplicate function parameter `{0}`")]
    DuplicateParameter(String),
    /// A numeric literal could not be parsed.
    #[error(transparent)]
    InvalidNumber(#[from] LiteralParseError),
}

/// Parses a source string into an expression tree.
///
/// # Examples
///
/// ```
/// use graphcalc_ast::{BinaryOp, Expr};
/// use graphcalc_parser::parse_expression;
///
/// let expr = parse_expression("2(x + 1)").unwrap();
/// assert!(matches!(expr, Expr::Binary { op: BinaryOp::Mul, .. }));
/// ```
pub fn parse_expression(source: &str) -> Result<Expr, ParseError> {
    parse_tokens(lex(source)?)
}

fn parse_tokens(tokens: Vec<Token>) -> Result<Expr, ParseError> {
    if tokens.is_empty() {
        return Err(ParseError::EmptyExpression);
    }

    if let Some(equal_index) = find_top_level_equal(&tokens) {
        let target = parse_assignment_target(&tokens[..equal_index])?;
        let rhs_tokens = tokens[equal_index + 1..].to_vec();
        if rhs_tokens.is_empty() {
            return Err(ParseError::UnexpectedEnd {
                expected: "assigned expression".to_owned(),
            });
        }
        let value = parse_tokens(rhs_tokens)?;
        return Ok(Expr::Assignment {
            target,
            value: value.boxed(),
        });
    }

    let mut parser = Parser {
        tokens,
        position: 0,
    };
    let expr = parser.parse_bp(0)?;
    parser.expect_end()?;
    Ok(expr)
}

fn find_top_level_equal(tokens: &[Token]) -> Option<usize> {
    let mut depth = 0usize;
    for (index, token) in tokens.iter().enumerate() {
        match token.kind {
            TokenKind::LeftParen => depth += 1,
            TokenKind::RightParen => depth = depth.saturating_sub(1),
            TokenKind::Equal if depth == 0 => return Some(index),
            _ => {}
        }
    }
    None
}

fn parse_assignment_target(tokens: &[Token]) -> Result<AssignmentTarget, ParseError> {
    match tokens {
        [single] => match &single.kind {
            TokenKind::Identifier(name) => Ok(AssignmentTarget::Variable(name.clone())),
            _ => Err(ParseError::InvalidAssignmentTarget),
        },
        [first, second, rest @ ..] => {
            let TokenKind::Identifier(name) = &first.kind else {
                return Err(ParseError::InvalidAssignmentTarget);
            };
            if !matches!(second.kind, TokenKind::LeftParen)
                || !rest
                    .last()
                    .is_some_and(|token| matches!(token.kind, TokenKind::RightParen))
            {
                return Err(ParseError::InvalidAssignmentTarget);
            }

            let parameter_tokens = &rest[..rest.len() - 1];
            let parameters = parse_parameter_list(parameter_tokens)?;
            Ok(AssignmentTarget::Function {
                name: name.clone(),
                parameters,
            })
        }
        _ => Err(ParseError::InvalidAssignmentTarget),
    }
}

fn parse_parameter_list(tokens: &[Token]) -> Result<Vec<String>, ParseError> {
    if tokens.is_empty() {
        return Ok(Vec::new());
    }

    let mut parameters = Vec::new();
    let mut seen = HashSet::new();
    let mut expect_identifier = true;

    for token in tokens {
        if expect_identifier {
            let TokenKind::Identifier(name) = &token.kind else {
                return Err(ParseError::InvalidAssignmentTarget);
            };
            if !seen.insert(name.clone()) {
                return Err(ParseError::DuplicateParameter(name.clone()));
            }
            parameters.push(name.clone());
            expect_identifier = false;
        } else if matches!(token.kind, TokenKind::Comma) {
            expect_identifier = true;
        } else {
            return Err(ParseError::InvalidAssignmentTarget);
        }
    }

    if expect_identifier {
        return Err(ParseError::InvalidAssignmentTarget);
    }

    Ok(parameters)
}

struct Parser {
    tokens: Vec<Token>,
    position: usize,
}

impl Parser {
    fn parse_bp(&mut self, min_bp: u8) -> Result<Expr, ParseError> {
        let mut lhs = self.parse_prefix()?;

        loop {
            if self
                .consume_if(|kind| matches!(kind, TokenKind::Bang))
                .is_some()
            {
                if FACTORIAL_LBP < min_bp {
                    self.position -= 1;
                    break;
                }
                lhs = Expr::Factorial { value: lhs.boxed() };
                continue;
            }

            if self.current_starts_implicit_rhs() {
                if MUL_LBP < min_bp {
                    break;
                }
                let rhs = self.parse_bp(MUL_RBP)?;
                lhs = Expr::Binary {
                    op: BinaryOp::Mul,
                    lhs: lhs.boxed(),
                    rhs: rhs.boxed(),
                };
                continue;
            }

            let Some((op, left_bp, right_bp)) = self.current_infix() else {
                break;
            };

            if left_bp < min_bp {
                break;
            }
            self.position += 1;
            let rhs = self.parse_bp(right_bp)?;
            lhs = Expr::Binary {
                op,
                lhs: lhs.boxed(),
                rhs: rhs.boxed(),
            };
        }

        Ok(lhs)
    }

    fn parse_prefix(&mut self) -> Result<Expr, ParseError> {
        let token = self
            .advance()
            .ok_or_else(|| ParseError::UnexpectedEnd {
                expected: "expression".to_owned(),
            })?
            .clone();

        match token.kind {
            TokenKind::Number(text) => NumericLiteral::parse(&text)
                .map(Expr::Number)
                .map_err(Into::into),
            TokenKind::Identifier(name) => self.parse_identifier(name),
            TokenKind::Plus => {
                let rhs = self.parse_bp(PREFIX_RBP)?;
                Ok(Expr::Unary {
                    op: UnaryOp::Pos,
                    rhs: rhs.boxed(),
                })
            }
            TokenKind::Minus => {
                let rhs = self.parse_bp(PREFIX_RBP)?;
                Ok(Expr::Unary {
                    op: UnaryOp::Neg,
                    rhs: rhs.boxed(),
                })
            }
            TokenKind::LeftParen => {
                let expr = self.parse_bp(0)?;
                self.expect_kind("`)`", |kind| matches!(kind, TokenKind::RightParen))?;
                Ok(expr)
            }
            kind => Err(ParseError::UnexpectedToken {
                expected: "expression".to_owned(),
                found: token_name(&kind),
                position: token.start,
            }),
        }
    }

    fn parse_identifier(&mut self, name: String) -> Result<Expr, ParseError> {
        if self
            .consume_if(|kind| matches!(kind, TokenKind::LeftParen))
            .is_none()
        {
            if is_natural_unary_function(&name) && self.current_starts_prefix_arg() {
                let arg = self.parse_bp(PREFIX_RBP)?;
                return Ok(Expr::FunctionCall {
                    name,
                    args: vec![arg],
                });
            }
            return Ok(Expr::Variable(name));
        }

        let mut args = Vec::new();
        if self
            .consume_if(|kind| matches!(kind, TokenKind::RightParen))
            .is_some()
        {
            return Ok(Expr::FunctionCall { name, args });
        }

        loop {
            args.push(self.parse_bp(0)?);
            if self
                .consume_if(|kind| matches!(kind, TokenKind::Comma))
                .is_some()
            {
                continue;
            }
            self.expect_kind("`)`", |kind| matches!(kind, TokenKind::RightParen))?;
            break;
        }

        Ok(Expr::FunctionCall { name, args })
    }

    fn current_infix(&self) -> Option<(BinaryOp, u8, u8)> {
        let kind = &self.current()?.kind;
        match kind {
            TokenKind::Plus => Some((BinaryOp::Add, ADD_LBP, ADD_RBP)),
            TokenKind::Minus => Some((BinaryOp::Sub, ADD_LBP, ADD_RBP)),
            TokenKind::Star => Some((BinaryOp::Mul, MUL_LBP, MUL_RBP)),
            TokenKind::Slash => Some((BinaryOp::Div, MUL_LBP, MUL_RBP)),
            TokenKind::Percent => Some((BinaryOp::Rem, MUL_LBP, MUL_RBP)),
            TokenKind::Caret => Some((BinaryOp::Pow, POW_LBP, POW_RBP)),
            _ => None,
        }
    }

    fn current_starts_implicit_rhs(&self) -> bool {
        self.current().is_some_and(|token| {
            matches!(
                token.kind,
                TokenKind::Number(_) | TokenKind::Identifier(_) | TokenKind::LeftParen
            )
        })
    }

    fn current_starts_prefix_arg(&self) -> bool {
        self.current().is_some_and(|token| {
            matches!(
                token.kind,
                TokenKind::Number(_)
                    | TokenKind::Identifier(_)
                    | TokenKind::Plus
                    | TokenKind::Minus
                    | TokenKind::LeftParen
            )
        })
    }

    fn expect_kind(
        &mut self,
        expected: &str,
        predicate: impl FnOnce(&TokenKind) -> bool,
    ) -> Result<(), ParseError> {
        let token = self
            .advance()
            .ok_or_else(|| ParseError::UnexpectedEnd {
                expected: expected.to_owned(),
            })?
            .clone();
        if predicate(&token.kind) {
            Ok(())
        } else {
            Err(ParseError::UnexpectedToken {
                expected: expected.to_owned(),
                found: token_name(&token.kind),
                position: token.start,
            })
        }
    }

    fn expect_end(&self) -> Result<(), ParseError> {
        if let Some(token) = self.current() {
            Err(ParseError::UnexpectedToken {
                expected: "end of expression".to_owned(),
                found: token_name(&token.kind),
                position: token.start,
            })
        } else {
            Ok(())
        }
    }

    fn consume_if(&mut self, predicate: impl FnOnce(&TokenKind) -> bool) -> Option<Token> {
        if self.current().is_some_and(|token| predicate(&token.kind)) {
            let token = self.tokens[self.position].clone();
            self.position += 1;
            Some(token)
        } else {
            None
        }
    }

    fn advance(&mut self) -> Option<&Token> {
        let token = self.tokens.get(self.position)?;
        self.position += 1;
        Some(token)
    }

    fn current(&self) -> Option<&Token> {
        self.tokens.get(self.position)
    }
}

fn token_name(kind: &TokenKind) -> String {
    match kind {
        TokenKind::Number(value) => format!("number `{value}`"),
        TokenKind::Identifier(name) => format!("identifier `{name}`"),
        TokenKind::Plus => "`+`".to_owned(),
        TokenKind::Minus => "`-`".to_owned(),
        TokenKind::Star => "`*`".to_owned(),
        TokenKind::Slash => "`/`".to_owned(),
        TokenKind::Percent => "`%`".to_owned(),
        TokenKind::Caret => "`^`".to_owned(),
        TokenKind::Bang => "`!`".to_owned(),
        TokenKind::LeftParen => "`(`".to_owned(),
        TokenKind::RightParen => "`)`".to_owned(),
        TokenKind::Comma => "`,`".to_owned(),
        TokenKind::Equal => "`=`".to_owned(),
    }
}

fn is_natural_unary_function(name: &str) -> bool {
    matches!(
        name,
        "sin"
            | "cos"
            | "tan"
            | "asin"
            | "acos"
            | "atan"
            | "sinh"
            | "cosh"
            | "tanh"
            | "ln"
            | "log"
            | "exp"
            | "sqrt"
            | "cbrt"
            | "abs"
            | "floor"
            | "ceil"
            | "round"
            | "factorial"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_implicit_multiplication_forms() {
        for input in ["2pi", "2(x+1)", "3sin(x)", "(x+1)(x-1)"] {
            let expr = parse_expression(input).unwrap();
            assert!(matches!(
                expr,
                Expr::Binary {
                    op: BinaryOp::Mul,
                    ..
                }
            ));
        }
    }

    #[test]
    fn exponentiation_is_right_associative() {
        let expr = parse_expression("2^3^2").unwrap();

        let Expr::Binary {
            op: BinaryOp::Pow,
            rhs,
            ..
        } = expr
        else {
            panic!("expected power expression");
        };
        assert!(matches!(
            *rhs,
            Expr::Binary {
                op: BinaryOp::Pow,
                ..
            }
        ));
    }

    #[test]
    fn unary_minus_has_lower_precedence_than_power() {
        let expr = parse_expression("-x^2").unwrap();

        let Expr::Unary {
            op: UnaryOp::Neg,
            rhs,
        } = expr
        else {
            panic!("expected unary expression");
        };
        assert!(matches!(
            *rhs,
            Expr::Binary {
                op: BinaryOp::Pow,
                ..
            }
        ));
    }

    #[test]
    fn parses_function_definition() {
        let expr = parse_expression("f(x, y)=x^2+y").unwrap();

        assert!(matches!(
            expr,
            Expr::Assignment {
                target: AssignmentTarget::Function { .. },
                ..
            }
        ));
    }

    #[test]
    fn parses_natural_unary_function_syntax() {
        let expr = parse_expression("sin x + sqrt 9").unwrap();

        let Expr::Binary {
            op: BinaryOp::Add,
            lhs,
            rhs,
        } = expr
        else {
            panic!("expected addition");
        };
        assert!(matches!(*lhs, Expr::FunctionCall { .. }));
        assert!(matches!(*rhs, Expr::FunctionCall { .. }));
    }
}

#[cfg(test)]
mod properties {
    use graphcalc_ast::Expr;
    use graphcalc_numerics::NumericLiteral;
    use num_rational::BigRational;
    use proptest::prelude::*;

    use super::parse_expression;

    proptest! {
        #[test]
        fn integer_literals_round_trip(value in -1_000_000i64..1_000_000) {
            let source = value.to_string();
            let expr = parse_expression(&source).unwrap();
            if value >= 0 {
                prop_assert!(matches!(expr, Expr::Number(NumericLiteral::Integer(parsed)) if parsed == value));
            } else {
                let Expr::Unary {
                    op: graphcalc_ast::UnaryOp::Neg,
                    rhs,
                } = expr
                else {
                    panic!("expected unary negation");
                };
                prop_assert!(matches!(*rhs, Expr::Number(NumericLiteral::Integer(parsed)) if parsed == -value));
            }
        }

        #[test]
        fn tenths_parse_as_exact_rationals(tenths in 0u32..10) {
            let source = format!("0.{tenths}");
            let Expr::Number(literal) = parse_expression(&source).unwrap() else {
                panic!("expected number");
            };
            let number = literal.to_number();
            let expected = BigRational::new(tenths.into(), 10.into());
            prop_assert_eq!(number.to_exact_rational().unwrap(), expected);
        }
    }
}
