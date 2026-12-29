//! Splits the text of a calculation into numbers, operators and brackets.

use super::CalcError;
use super::number::{self, Literal};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Token {
    Number(Literal),
    Plus,
    Minus,
    Times,
    Divide,
    Power,
    /// A raised digit after a value: `²` or `³`.
    Raised(i32),
    Percent,
    Open,
    Close,
    Function(Function),
    Equals,
}

impl Token {
    pub(super) fn literal(&self) -> Option<Literal> {
        match *self {
            Self::Number(literal) => Some(literal),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Function {
    Sqrt,
    Abs,
    Round,
}

pub(super) fn scan(text: &str) -> Result<Vec<Token>, CalcError> {
    let chars: Vec<char> = text.chars().collect();
    let mut tokens = Vec::new();
    let mut at = 0;
    while let Some(&c) = chars.get(at) {
        let next = chars.get(at + 1).copied();
        let end = if c.is_whitespace() {
            at + 1
        } else if c.is_ascii_digit()
            || (matches!(c, '.' | ',') && next.is_some_and(|next| next.is_ascii_digit()))
        {
            let end = number::end_of(&chars, at);
            tokens.push(Token::Number(number::read(&chars[at..end])?));
            end
        } else if c == '*' && next == Some('*') {
            tokens.push(Token::Power);
            at + 2
        } else if let Some(token) = symbol(c) {
            tokens.push(token);
            at + 1
        } else if c.is_alphabetic() {
            let length = chars[at..].iter().take_while(|c| c.is_alphabetic()).count();
            tokens.push(word(&chars[at..at + length])?);
            at + length
        } else {
            return Err(CalcError::Syntax);
        };
        at = end;
    }
    Ok(tokens)
}

fn symbol(c: char) -> Option<Token> {
    Some(match c {
        '+' => Token::Plus,
        // Hyphen, minus sign and en dash: text from a word processor
        // rarely holds a plain hyphen.
        '-' | '\u{2212}' | '\u{2013}' => Token::Minus,
        '*' | '\u{d7}' | '\u{b7}' | '\u{22c5}' => Token::Times,
        '/' | '\u{f7}' | '\u{2215}' => Token::Divide,
        '^' => Token::Power,
        '\u{b2}' => Token::Raised(2),
        '\u{b3}' => Token::Raised(3),
        '%' => Token::Percent,
        '(' => Token::Open,
        ')' => Token::Close,
        '\u{221a}' => Token::Function(Function::Sqrt),
        '=' => Token::Equals,
        _ => return None,
    })
}

/// A run of letters. Only the letter `x` between two values and the names
/// of the functions mean something; any other word makes the text prose.
fn word(letters: &[char]) -> Result<Token, CalcError> {
    let name: String = letters.iter().flat_map(|c| c.to_lowercase()).collect();
    match name.as_str() {
        "x" => Ok(Token::Times),
        "sqrt" => Ok(Token::Function(Function::Sqrt)),
        "abs" => Ok(Token::Function(Function::Abs)),
        "round" => Ok(Token::Function(Function::Round)),
        _ => Err(CalcError::Syntax),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(text: &str) -> Vec<Token> {
        scan(text).unwrap()
    }

    #[test]
    fn every_spelling_of_an_operator_gives_the_same_token() {
        for (text, token) in [
            ("+", Token::Plus),
            ("-", Token::Minus),
            ("\u{2212}", Token::Minus),
            ("\u{2013}", Token::Minus),
            ("*", Token::Times),
            ("x", Token::Times),
            ("X", Token::Times),
            ("\u{d7}", Token::Times),
            ("\u{b7}", Token::Times),
            ("/", Token::Divide),
            ("\u{f7}", Token::Divide),
            ("^", Token::Power),
            ("**", Token::Power),
            ("\u{b2}", Token::Raised(2)),
            ("\u{b3}", Token::Raised(3)),
            ("\u{221a}", Token::Function(Function::Sqrt)),
            ("SQRT", Token::Function(Function::Sqrt)),
            ("Abs", Token::Function(Function::Abs)),
            ("round", Token::Function(Function::Round)),
        ] {
            assert_eq!(kinds(text), [token], "{text}");
        }
    }

    #[test]
    fn white_space_of_any_kind_separates_tokens() {
        let tokens = kinds(" 2\t+\u{a0}3 ");
        assert_eq!(tokens.len(), 3);
        assert_eq!(tokens[1], Token::Plus);
    }

    #[test]
    fn a_number_keeps_its_separators() {
        let tokens = kinds("1.234,5+2");
        assert_eq!(tokens.len(), 3);
        assert!(tokens[0].literal().is_some());
        assert_eq!(tokens[1].literal(), None);
    }

    #[test]
    fn unknown_words_and_signs_are_refused() {
        for text in [
            "pi",
            "xx",
            "2 apples",
            "sqrtx",
            "a+b",
            "1 & 2",
            "1 : 2",
            "$5",
            "2 + 2\u{200b}",
            "\u{ff11}+\u{ff12}",
            "5!",
            "1e5",
            "[1]",
        ] {
            assert_eq!(scan(text), Err(CalcError::Syntax), "{text}");
        }
    }
}
