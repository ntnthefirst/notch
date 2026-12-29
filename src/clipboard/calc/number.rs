//! Numbers as people write them: `1.234,56`, `1,234.56`, `1 234,5`.
//!
//! A point or a comma can be the decimal mark or a thousands separator.
//! Most numbers read one way only. One shape does not: a single mark
//! before exactly three digits, as in `1.234`. Such a number is kept
//! unclear until the rest of the expression shows which mark is which.

use super::{CalcError, Decimal};

/// Spaces that may group digits by three: space, no-break space, narrow
/// no-break space and thin space.
const GROUP_SPACES: [char; 4] = [' ', '\u{a0}', '\u{202f}', '\u{2009}'];

/// Digits between two thousands separators.
const GROUP_SIZE: usize = 3;

/// A number as written.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Literal {
    /// Reads one way only.
    Clear {
        value: f64,
        /// The decimal mark this number proves, also when it only shows
        /// the other mark as a thousands separator.
        decimal: Option<Decimal>,
        grouping: Option<char>,
    },
    /// One mark before exactly three digits.
    Unclear {
        mark: Decimal,
        as_thousands: f64,
        as_fraction: f64,
    },
}

impl Literal {
    /// The number, given the decimal mark of its expression. An unclear
    /// number has no value while that mark is unknown.
    pub(super) fn value(self, decimal: Option<Decimal>) -> Option<f64> {
        match self {
            Self::Clear { value, .. } => Some(value),
            Self::Unclear {
                mark,
                as_thousands,
                as_fraction,
            } => decimal.map(|decimal| {
                if decimal == mark {
                    as_fraction
                } else {
                    as_thousands
                }
            }),
        }
    }
}

/// How the numbers of one expression are written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Style {
    pub decimal: Option<Decimal>,
    pub grouping: Option<char>,
}

/// Works out the style all numbers of an expression share. Fails when two
/// numbers prove different decimal marks, or when an unclear number has
/// nothing to settle it.
pub(super) fn settle(literals: &[Literal]) -> Result<Style, CalcError> {
    let mut style = Style::default();
    for literal in literals {
        if let Literal::Clear {
            decimal, grouping, ..
        } = *literal
        {
            if decimal.is_some() && style.decimal.is_some() && decimal != style.decimal {
                return Err(CalcError::UnclearNumber);
            }
            style.decimal = style.decimal.or(decimal);
            style.grouping = style.grouping.or(grouping);
        }
    }
    for literal in literals {
        if let Literal::Unclear { mark, .. } = *literal {
            let decimal = style.decimal.ok_or(CalcError::UnclearNumber)?;
            if decimal != mark {
                style.grouping = style.grouping.or(Some(mark.mark()));
            }
        }
    }
    Ok(style)
}

/// Where the number that starts at `start` ends.
pub(super) fn end_of(chars: &[char], start: usize) -> usize {
    let mut at = start;
    while let Some(&c) = chars.get(at) {
        let digit_follows = chars.get(at + 1).is_some_and(char::is_ascii_digit);
        let after_digit = at > start && chars[at - 1].is_ascii_digit();
        let belongs = c.is_ascii_digit()
            || (matches!(c, '.' | ',') && digit_follows)
            || (GROUP_SPACES.contains(&c) && after_digit && group_follows(chars, at + 1));
        if !belongs {
            break;
        }
        at += 1;
    }
    at
}

/// Whether exactly one group of digits starts at `at`. Two numbers side by
/// side are never an expression, so digits that follow a space in a group
/// of three can only belong to the same number.
fn group_follows(chars: &[char], at: usize) -> bool {
    let rest = chars.get(at..).unwrap_or_default();
    rest.iter().take_while(|c| c.is_ascii_digit()).count() == GROUP_SIZE
}

/// What the marks of a number mean.
enum Layout {
    Whole {
        grouping: Option<char>,
        implies: Option<Decimal>,
    },
    Fraction {
        decimal: Decimal,
        grouping: Option<char>,
    },
    Unclear(Decimal),
}

/// Reads a number found by [`end_of`].
pub(super) fn read(raw: &[char]) -> Result<Literal, CalcError> {
    let mut groups = vec![String::new()];
    let mut marks = Vec::new();
    for &c in raw {
        if c.is_ascii_digit() {
            if let Some(group) = groups.last_mut() {
                group.push(c);
            }
        } else {
            marks.push(c);
            groups.push(String::new());
        }
    }
    match layout(&marks, &groups)? {
        Layout::Whole { grouping, implies } => Ok(Literal::Clear {
            value: number(&groups, None)?,
            decimal: implies,
            grouping,
        }),
        Layout::Fraction { decimal, grouping } => {
            let (fraction, whole) = groups.split_last().ok_or(CalcError::Syntax)?;
            Ok(Literal::Clear {
                value: number(whole, Some(fraction))?,
                decimal: Some(decimal),
                grouping,
            })
        }
        Layout::Unclear(mark) => {
            let (fraction, whole) = groups.split_last().ok_or(CalcError::Syntax)?;
            Ok(Literal::Unclear {
                mark,
                as_thousands: number(&groups, None)?,
                as_fraction: number(whole, Some(fraction))?,
            })
        }
    }
}

fn layout(marks: &[char], groups: &[String]) -> Result<Layout, CalcError> {
    let Some((&last, earlier)) = marks.split_last() else {
        return Ok(Layout::Whole {
            grouping: None,
            implies: None,
        });
    };
    let last_decimal = Decimal::from_mark(last);
    if let Some(&space) = marks.iter().find(|mark| GROUP_SPACES.contains(mark)) {
        // With spaces between the thousands, a point or comma can only be
        // the decimal mark, and only at the very end.
        if !earlier.iter().all(|mark| GROUP_SPACES.contains(mark)) {
            return Err(CalcError::Syntax);
        }
        return Ok(match last_decimal {
            Some(decimal) => Layout::Fraction {
                decimal,
                grouping: Some(space),
            },
            None => Layout::Whole {
                grouping: Some(space),
                implies: None,
            },
        });
    }
    let decimal = last_decimal.ok_or(CalcError::Syntax)?;
    let other = decimal.other();
    if earlier.is_empty() {
        return Ok(lone_mark(decimal, groups));
    }
    if earlier.iter().all(|&mark| mark == last) {
        // The same mark twice cannot be a decimal mark.
        return Ok(Layout::Whole {
            grouping: Some(last),
            implies: Some(other),
        });
    }
    if earlier.iter().all(|&mark| mark == other.mark()) {
        return Ok(Layout::Fraction {
            decimal,
            grouping: Some(other.mark()),
        });
    }
    Err(CalcError::Syntax)
}

/// A number with a single point or comma.
fn lone_mark(mark: Decimal, groups: &[String]) -> Layout {
    let whole = groups.first().map_or("", String::as_str);
    let fraction = groups.last().map_or("", String::as_str);
    let could_be_thousands =
        fraction.len() == GROUP_SIZE && (1..=GROUP_SIZE).contains(&whole.len());
    if could_be_thousands && !whole.starts_with('0') {
        Layout::Unclear(mark)
    } else {
        Layout::Fraction {
            decimal: mark,
            grouping: None,
        }
    }
}

/// The value of the digit groups of a whole part and an optional fraction.
fn number(whole: &[String], fraction: Option<&String>) -> Result<f64, CalcError> {
    let (first, rest) = whole.split_first().ok_or(CalcError::Syntax)?;
    let grouped = !rest.is_empty();
    // "007" is a code, not a number. A lone zero before a decimal mark is
    // fine, and so is nothing at all, as in ".5".
    let leading_zero = first.len() > 1 && first.starts_with('0');
    let first_fits = if grouped {
        (1..=GROUP_SIZE).contains(&first.len()) && !first.starts_with('0')
    } else {
        fraction.is_some() || !first.is_empty()
    };
    if leading_zero || !first_fits || rest.iter().any(|group| group.len() != GROUP_SIZE) {
        return Err(CalcError::Syntax);
    }
    let mut digits = whole.concat();
    if let Some(fraction) = fraction {
        if fraction.is_empty() {
            return Err(CalcError::Syntax);
        }
        digits.push('.');
        digits.push_str(fraction);
    }
    digits.parse().map_err(|_| CalcError::Syntax)
}

#[cfg(test)]
mod tests;
