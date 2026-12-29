//! A small arithmetic evaluator for calculations found on the clipboard.
//!
//! It knows numbers, `+ - * /` (also written `x`, `×`, `·` and `÷`), powers
//! (`^`, `**`, `²`, `³`), percentages, brackets, and the functions `sqrt`
//! (`√`), `abs` and `round`. There are no variables and nothing that can
//! run long: length and nesting are bounded, and every failure is a value.
//!
//! Numbers may use a decimal comma or point, with thousands separators. A
//! number that reads two ways, such as `1.234`, is settled by the other
//! numbers of the same expression or else refused. It is never guessed.

mod format;
mod number;
mod parser;
mod tokens;

#[cfg(test)]
mod tests;

use crate::theme::clipboard::{CALC_MAX_LENGTH, CALC_MAX_MAGNITUDE};
use tokens::Token;

/// The mark between the whole part of a number and its fraction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decimal {
    Comma,
    Point,
}

impl Decimal {
    pub const fn mark(self) -> char {
        match self {
            Self::Comma => ',',
            Self::Point => '.',
        }
    }

    const fn from_mark(mark: char) -> Option<Self> {
        match mark {
            ',' => Some(Self::Comma),
            '.' => Some(Self::Point),
            _ => None,
        }
    }

    const fn other(self) -> Self {
        match self {
            Self::Comma => Self::Point,
            Self::Point => Self::Comma,
        }
    }
}

/// Why a text has no result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalcError {
    /// There is nothing to calculate.
    Empty,
    TooLong,
    /// Brackets, signs or powers nest too far.
    TooDeep,
    /// The text is not an arithmetic expression.
    Syntax,
    /// A number reads two ways and nothing in the expression settles it.
    UnclearNumber,
    DivisionByZero,
    /// The answer is not a real number, such as the root of a negative one.
    NotReal,
    /// The answer is too large to show exactly.
    OutOfRange,
}

/// The result of a calculation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outcome {
    pub value: f64,
    /// How many operations the expression held. A lone number has none.
    pub operations: u32,
    decimal: Option<Decimal>,
    grouping: Option<char>,
}

impl Outcome {
    /// The decimal mark the expression used, when it showed one.
    pub fn decimal(&self) -> Option<Decimal> {
        self.decimal
    }

    /// The result as text, written the way the expression wrote its
    /// numbers. `fallback` is the decimal mark for an expression that
    /// showed none, such as `7 / 2`.
    pub fn format(&self, fallback: Decimal) -> String {
        let decimal = self.decimal.unwrap_or(fallback);
        format::write(self.value, decimal.mark(), self.grouping)
    }
}

/// Works out an arithmetic expression. A single `=` at the end is allowed.
pub fn evaluate(input: &str) -> Result<Outcome, CalcError> {
    let text = input.trim();
    if text.is_empty() {
        return Err(CalcError::Empty);
    }
    if text.len() > CALC_MAX_LENGTH {
        return Err(CalcError::TooLong);
    }
    let mut tokens = tokens::scan(text)?;
    if tokens.last() == Some(&Token::Equals) {
        tokens.pop();
    }
    let literals: Vec<_> = tokens.iter().filter_map(Token::literal).collect();
    let style = number::settle(&literals)?;
    let (value, operations) = parser::run(&tokens, style.decimal)?;
    if !value.is_finite() || value.abs() >= CALC_MAX_MAGNITUDE {
        return Err(CalcError::OutOfRange);
    }
    Ok(Outcome {
        value,
        operations,
        decimal: style.decimal,
        grouping: style.grouping,
    })
}
