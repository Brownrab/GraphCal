//! Lexical analysis for GraphCalc expressions.
//!
//! The lexer converts source text into tokens only. It does not infer
//! precedence, insert implicit multiplication, or evaluate constants.

use graphcalc_numerics::NumericLiteral;
use thiserror::Error;

/// A lexical token with a character span in the original source.
#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    /// Token kind.
    pub kind: TokenKind,
    /// Start character offset.
    pub start: usize,
    /// End character offset, exclusive.
    pub end: usize,
}

/// Token kinds emitted by the expression lexer.
#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    /// A numeric literal as source text.
    Number(String),
    /// An identifier, function name, variable name, or symbolic constant.
    Identifier(String),
    /// `+`
    Plus,
    /// `-`
    Minus,
    /// `*`
    Star,
    /// `/`
    Slash,
    /// `%` or `mod`
    Percent,
    /// `^`
    Caret,
    /// `!`
    Bang,
    /// `(`
    LeftParen,
    /// `)`
    RightParen,
    /// `,`
    Comma,
    /// `=`
    Equal,
}

/// Error returned when source text cannot be tokenized.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum LexError {
    /// A numeric literal failed to parse.
    #[error("invalid number `{text}` at character {start}")]
    InvalidNumber {
        /// Literal text.
        text: String,
        /// Start character offset.
        start: usize,
    },
    /// The lexer found a character it does not understand.
    #[error("unexpected character `{ch}` at character {position}")]
    UnexpectedCharacter {
        /// Unexpected character.
        ch: char,
        /// Character offset.
        position: usize,
    },
}

/// Converts source text into tokens.
///
/// # Examples
///
/// ```
/// use graphcalc_lexer::{lex, TokenKind};
///
/// let tokens = lex("2pi + sin(x)").unwrap();
/// assert!(matches!(&tokens[0].kind, TokenKind::Number(text) if text == "2"));
/// assert!(matches!(tokens[1].kind, TokenKind::Identifier(_)));
/// ```
pub fn lex(source: &str) -> Result<Vec<Token>, LexError> {
    let chars: Vec<char> = source.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;

    while i < chars.len() {
        let ch = chars[i];

        if ch.is_whitespace() {
            i += 1;
            continue;
        }

        if starts_number(&chars, i) {
            let start = i;
            i = scan_number(&chars, i);
            let text: String = chars[start..i].iter().collect();
            if text.is_empty() || !is_valid_number_text(&text) {
                return Err(LexError::InvalidNumber { text, start });
            }
            tokens.push(Token {
                kind: TokenKind::Number(text),
                start,
                end: i,
            });
            continue;
        }

        if is_identifier_start(ch) {
            let start = i;
            i += 1;
            while i < chars.len() && is_identifier_continue(chars[i]) {
                i += 1;
            }
            let text: String = chars[start..i].iter().collect();
            let kind = if text == "mod" {
                TokenKind::Percent
            } else {
                TokenKind::Identifier(text)
            };
            tokens.push(Token {
                kind,
                start,
                end: i,
            });
            continue;
        }

        if ch == '√' {
            tokens.push(Token {
                kind: TokenKind::Identifier("sqrt".to_owned()),
                start: i,
                end: i + 1,
            });
            i += 1;
            continue;
        }

        let kind = match ch {
            '+' => TokenKind::Plus,
            '-' | '−' => TokenKind::Minus,
            '*' | '×' => TokenKind::Star,
            '/' | '÷' => TokenKind::Slash,
            '%' => TokenKind::Percent,
            '^' => TokenKind::Caret,
            '!' => TokenKind::Bang,
            '(' => TokenKind::LeftParen,
            ')' => TokenKind::RightParen,
            ',' => TokenKind::Comma,
            '=' => TokenKind::Equal,
            _ => {
                return Err(LexError::UnexpectedCharacter { ch, position: i });
            }
        };

        tokens.push(Token {
            kind,
            start: i,
            end: i + 1,
        });
        i += 1;
    }

    Ok(tokens)
}

fn is_valid_number_text(text: &str) -> bool {
    NumericLiteral::parse(text).is_ok()
}

fn starts_number(chars: &[char], index: usize) -> bool {
    chars[index].is_ascii_digit()
        || (chars[index] == '.'
            && chars
                .get(index + 1)
                .is_some_and(|next| next.is_ascii_digit()))
}

fn scan_number(chars: &[char], mut index: usize) -> usize {
    while index < chars.len() && chars[index].is_ascii_digit() {
        index += 1;
    }

    if chars.get(index) == Some(&'.')
        || (chars.get(index) == Some(&'/')
            && chars.get(index + 1).is_some_and(|ch| ch.is_ascii_digit()))
    {
        index += 1;
        while index < chars.len() && chars[index].is_ascii_digit() {
            index += 1;
        }
    }

    if matches!(chars.get(index), Some('e' | 'E')) {
        let exponent = index;
        let mut next = index + 1;
        if matches!(chars.get(next), Some('+' | '-')) {
            next += 1;
        }

        if chars.get(next).is_some_and(|ch| ch.is_ascii_digit()) {
            index = next + 1;
            while index < chars.len() && chars[index].is_ascii_digit() {
                index += 1;
            }
        } else {
            index = exponent;
        }
    }

    if matches!(chars.get(index), Some('m' | 'M')) {
        index += 1;
    }

    index
}

fn is_identifier_start(ch: char) -> bool {
    ch == '_' || ch.is_alphabetic()
}

fn is_identifier_continue(ch: char) -> bool {
    ch == '_' || ch.is_alphanumeric()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_e_constant_separate_from_numeric_literal() {
        let tokens = lex("2e").unwrap();

        assert_eq!(tokens.len(), 2);
        assert!(matches!(&tokens[0].kind, TokenKind::Number(text) if text == "2"));
        assert_eq!(tokens[1].kind, TokenKind::Identifier("e".to_owned()));
    }

    #[test]
    fn accepts_scientific_notation() {
        let tokens = lex("1.25e-3").unwrap();

        assert_eq!(tokens.len(), 1);
        assert!(matches!(&tokens[0].kind, TokenKind::Number(text) if text == "1.25e-3"));
    }

    #[test]
    fn normalizes_unicode_sqrt() {
        let tokens = lex("√(9)").unwrap();

        assert_eq!(tokens[0].kind, TokenKind::Identifier("sqrt".to_owned()));
    }

    #[test]
    fn lexes_fraction_literals() {
        let tokens = lex("1/3").unwrap();
        assert_eq!(tokens.len(), 1);
        assert!(matches!(&tokens[0].kind, TokenKind::Number(text) if text == "1/3"));

        let tokens_spaced = lex("1 / 3").unwrap();
        assert_eq!(tokens_spaced.len(), 3);
        assert!(matches!(&tokens_spaced[0].kind, TokenKind::Number(text) if text == "1"));
        assert!(matches!(&tokens_spaced[1].kind, TokenKind::Slash));
        assert!(matches!(&tokens_spaced[2].kind, TokenKind::Number(text) if text == "3"));

        let tokens_expr = lex("1/x").unwrap();
        assert_eq!(tokens_expr.len(), 3);
        assert!(matches!(&tokens_expr[0].kind, TokenKind::Number(text) if text == "1"));
        assert!(matches!(&tokens_expr[1].kind, TokenKind::Slash));
        assert!(matches!(&tokens_expr[2].kind, TokenKind::Identifier(name) if name == "x"));
    }

    #[test]
    fn lexes_bigdecimal_suffix() {
        let tokens = lex("12.34m").unwrap();
        assert_eq!(tokens.len(), 1);
        assert!(matches!(&tokens[0].kind, TokenKind::Number(text) if text == "12.34m"));
    }
}
