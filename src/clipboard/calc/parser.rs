//! Works out the value of a token list by recursive descent.
//!
//! Lowest to highest: sums, products, signs, powers, then the marks that
//! follow a value (`%`, `²`), then numbers, brackets and functions.

use super::tokens::{Function, Token};
use super::{CalcError, Decimal};
use crate::theme::clipboard::CALC_MAX_DEPTH;

const PERCENT: f64 = 100.0;

/// A value on its way up through the grammar.
#[derive(Clone, Copy)]
struct Value {
    number: f64,
    /// Written as a bare percentage, such as `21%`. A sum treats that as a
    /// share of what it is added to.
    percent: bool,
}

impl Value {
    const fn plain(number: f64) -> Self {
        Self {
            number,
            percent: false,
        }
    }
}

type Parsed = Result<Value, CalcError>;

struct Parser<'a> {
    tokens: &'a [Token],
    at: usize,
    decimal: Option<Decimal>,
    depth: usize,
    operations: u32,
}

/// The value of the whole token list, and how many operations it held.
pub(super) fn run(tokens: &[Token], decimal: Option<Decimal>) -> Result<(f64, u32), CalcError> {
    let mut parser = Parser {
        tokens,
        at: 0,
        decimal,
        depth: 0,
        operations: 0,
    };
    let value = parser.sum()?;
    if parser.at != tokens.len() {
        return Err(CalcError::Syntax);
    }
    Ok((value.number, parser.operations))
}

impl Parser<'_> {
    fn peek(&self) -> Option<Token> {
        self.tokens.get(self.at).copied()
    }

    fn next(&mut self) -> Option<Token> {
        let token = self.peek();
        self.at += 1;
        token
    }

    /// Parses one level deeper, unless the text nests too far. This is
    /// what keeps the recursion bounded whatever the input.
    fn nested(&mut self, parse: fn(&mut Self) -> Parsed) -> Parsed {
        if self.depth == CALC_MAX_DEPTH {
            return Err(CalcError::TooDeep);
        }
        self.depth += 1;
        let value = parse(self);
        self.depth -= 1;
        value
    }

    fn sum(&mut self) -> Parsed {
        let mut left = self.product()?;
        loop {
            let sign = match self.peek() {
                Some(Token::Plus) => 1.0,
                Some(Token::Minus) => -1.0,
                _ => return Ok(left),
            };
            self.at += 1;
            let right = self.product()?;
            // "100 + 21%" means 21% of the 100, as on a pocket calculator.
            let amount = if right.percent {
                left.number * right.number
            } else {
                right.number
            };
            left = Value::plain(left.number + sign * amount);
            self.operations += 1;
        }
    }

    fn product(&mut self) -> Parsed {
        let mut left = self.signed()?;
        loop {
            let divide = match self.peek() {
                Some(Token::Times) => {
                    self.at += 1;
                    false
                }
                Some(Token::Divide) => {
                    self.at += 1;
                    true
                }
                // "2(3 + 4)" and "2√9" multiply without a sign.
                Some(Token::Open | Token::Function(_)) => false,
                _ => return Ok(left),
            };
            let right = self.signed()?;
            if divide && right.number == 0.0 {
                return Err(CalcError::DivisionByZero);
            }
            left = Value::plain(if divide {
                left.number / right.number
            } else {
                left.number * right.number
            });
            self.operations += 1;
        }
    }

    fn signed(&mut self) -> Parsed {
        match self.peek() {
            Some(Token::Minus) => {
                self.at += 1;
                let value = self.nested(Self::signed)?;
                Ok(Value {
                    number: -value.number,
                    percent: value.percent,
                })
            }
            Some(Token::Plus) => {
                self.at += 1;
                self.nested(Self::signed)
            }
            _ => self.power(),
        }
    }

    /// Powers group from the right, and bind tighter than a sign in front:
    /// `-2^2` is -4 and `2^3^2` is 2^9.
    fn power(&mut self) -> Parsed {
        let base = self.marked()?;
        if self.peek() != Some(Token::Power) {
            return Ok(base);
        }
        self.at += 1;
        let exponent = self.nested(Self::signed)?;
        self.operations += 1;
        raise(base.number, exponent.number).map(Value::plain)
    }

    /// A value and the marks written after it.
    fn marked(&mut self) -> Parsed {
        let mut value = self.primary()?;
        loop {
            value = match self.peek() {
                Some(Token::Percent) => Value {
                    number: value.number / PERCENT,
                    percent: true,
                },
                Some(Token::Raised(exponent)) => {
                    self.operations += 1;
                    Value::plain(raise(value.number, f64::from(exponent))?)
                }
                _ => return Ok(value),
            };
            self.at += 1;
        }
    }

    fn primary(&mut self) -> Parsed {
        match self.next() {
            Some(Token::Number(literal)) => literal
                .value(self.decimal)
                .map(Value::plain)
                .ok_or(CalcError::UnclearNumber),
            Some(Token::Open) => {
                let inner = self.nested(Self::sum)?;
                if self.next() != Some(Token::Close) {
                    return Err(CalcError::Syntax);
                }
                Ok(Value::plain(inner.number))
            }
            Some(Token::Function(function)) => {
                // A function takes the one value after it: brackets, or a
                // bare number as in "√16".
                let argument = self.nested(Self::primary)?;
                self.operations += 1;
                apply(function, argument.number).map(Value::plain)
            }
            _ => Err(CalcError::Syntax),
        }
    }
}

fn raise(base: f64, exponent: f64) -> Result<f64, CalcError> {
    let value = base.powf(exponent);
    if value.is_nan() {
        Err(CalcError::NotReal)
    } else if value.is_infinite() {
        Err(if base == 0.0 {
            CalcError::DivisionByZero
        } else {
            CalcError::OutOfRange
        })
    } else {
        Ok(value)
    }
}

fn apply(function: Function, argument: f64) -> Result<f64, CalcError> {
    match function {
        Function::Sqrt if argument < 0.0 => Err(CalcError::NotReal),
        Function::Sqrt => Ok(argument.sqrt()),
        Function::Abs => Ok(argument.abs()),
        Function::Round => Ok(argument.round()),
    }
}
