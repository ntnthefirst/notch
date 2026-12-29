//! The `d` attribute of a path: every SVG path command, absolute and
//! relative, reduced to figures of lines and cubic curves.

use super::arc::{self, Arc};
use super::figure::{Fig, Pt, Seg, TINY};

/// Reads path data into figures.
pub fn parse(data: &str) -> Result<Vec<Fig>, String> {
    let mut pen = Pen::default();
    let mut tokens = Tokens { rest: data };
    let mut command = None;
    loop {
        tokens.skip_separators();
        if tokens.rest.is_empty() {
            break;
        }
        if let Some(letter) = tokens.letter() {
            command = Some(letter);
            if letter.eq_ignore_ascii_case(&'z') {
                pen.close()?;
                continue;
            }
        }
        let Some(letter) = command else {
            return Err("path data must start with a command".to_owned());
        };
        if letter.eq_ignore_ascii_case(&'z') {
            return Err("numbers follow a close command".to_owned());
        }
        pen.draw(letter, &mut tokens)?;
        // More numbers after a move are lines, as SVG prescribes.
        command = Some(match letter {
            'M' => 'L',
            'm' => 'l',
            other => other,
        });
    }
    pen.finish()
}

/// Splits path data into command letters and numbers.
struct Tokens<'a> {
    rest: &'a str,
}

impl Tokens<'_> {
    fn skip_separators(&mut self) {
        self.rest = self
            .rest
            .trim_start_matches(|c: char| c.is_ascii_whitespace() || c == ',');
    }

    fn letter(&mut self) -> Option<char> {
        let letter = self.rest.chars().next().filter(char::is_ascii_alphabetic)?;
        self.rest = &self.rest[1..];
        Some(letter)
    }

    fn number(&mut self) -> Result<f64, String> {
        self.skip_separators();
        let bytes = self.rest.as_bytes();
        let mut end = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
        let digits = |from: usize| {
            bytes[from..]
                .iter()
                .take_while(|b| b.is_ascii_digit())
                .count()
        };
        end += digits(end);
        if bytes.get(end) == Some(&b'.') {
            end += 1 + digits(end + 1);
        }
        if matches!(bytes.get(end), Some(b'e' | b'E')) {
            let sign = usize::from(matches!(bytes.get(end + 1), Some(b'+' | b'-')));
            let exponent = digits(end + 1 + sign);
            if exponent > 0 {
                end += 1 + sign + exponent;
            }
        }
        let (text, rest) = self.rest.split_at(end);
        let value = text
            .parse::<f64>()
            .map_err(|_| format!("a number is expected at {:?}", clip(self.rest)))?;
        self.rest = rest;
        Ok(value)
    }

    /// Two numbers as a point, counted from `base`.
    fn point(&mut self, base: Pt) -> Result<Pt, String> {
        let (x, y) = (self.number()?, self.number()?);
        Ok(Pt::new(base.x + x, base.y + y))
    }

    /// An arc flag is a single 0 or 1 and may touch what follows it.
    fn flag(&mut self) -> Result<bool, String> {
        self.skip_separators();
        let flag = match self.rest.as_bytes().first() {
            Some(b'0') => false,
            Some(b'1') => true,
            _ => return Err(format!("an arc flag is expected at {:?}", clip(self.rest))),
        };
        self.rest = &self.rest[1..];
        Ok(flag)
    }
}

/// The start of what is left, for an error message.
fn clip(rest: &str) -> &str {
    rest.get(..rest.len().min(12)).unwrap_or(rest)
}

/// Follows the commands and collects the figures they draw.
#[derive(Default)]
struct Pen {
    done: Vec<Fig>,
    current: Option<Fig>,
    at: Pt,
    /// Where the current figure started: a close command returns here.
    start: Pt,
    /// The last control point, for the commands that mirror it.
    cubic_control: Option<Pt>,
    quadratic_control: Option<Pt>,
}

impl Pen {
    fn draw(&mut self, letter: char, tokens: &mut Tokens<'_>) -> Result<(), String> {
        let here = self.at;
        // What the numbers of a relative command are counted from.
        let base = if letter.is_ascii_lowercase() {
            here
        } else {
            Pt::default()
        };
        let (mut cubic, mut quadratic) = (None, None);
        match letter.to_ascii_uppercase() {
            'M' => self.begin(tokens.point(base)?),
            'L' => self.push(Seg::Line(tokens.point(base)?))?,
            'H' => self.push(Seg::Line(Pt::new(base.x + tokens.number()?, here.y)))?,
            'V' => self.push(Seg::Line(Pt::new(here.x, base.y + tokens.number()?)))?,
            'C' | 'S' => {
                let first = if letter.eq_ignore_ascii_case(&'c') {
                    tokens.point(base)?
                } else {
                    mirrored(self.cubic_control, here)
                };
                let (second, end) = (tokens.point(base)?, tokens.point(base)?);
                cubic = Some(second);
                self.push(Seg::Curve(first, second, end))?;
            }
            'Q' | 'T' => {
                let control = if letter.eq_ignore_ascii_case(&'q') {
                    tokens.point(base)?
                } else {
                    mirrored(self.quadratic_control, here)
                };
                let end = tokens.point(base)?;
                quadratic = Some(control);
                let third = 2.0 / 3.0;
                let (first, second) = (here.towards(control, third), end.towards(control, third));
                self.push(Seg::Curve(first, second, end))?;
            }
            'A' => {
                let arc = Arc {
                    radius_x: tokens.number()?,
                    radius_y: tokens.number()?,
                    rotation: tokens.number()?,
                    large: tokens.flag()?,
                    sweep: tokens.flag()?,
                    to: tokens.point(base)?,
                };
                for curve in arc::to_curves(here, &arc) {
                    self.push(curve)?;
                }
            }
            _ => return Err(format!("{letter} is not a path command")),
        }
        self.cubic_control = cubic;
        self.quadratic_control = quadratic;
        Ok(())
    }

    fn begin(&mut self, at: Pt) {
        self.done.extend(self.current.take());
        self.current = Some(Fig {
            start: at,
            segs: Vec::new(),
            closed: false,
        });
        self.at = at;
        self.start = at;
    }

    fn push(&mut self, seg: Seg) -> Result<(), String> {
        let Some(figure) = self.current.as_mut() else {
            // After a close, drawing goes on from where the figure started.
            if self.done.is_empty() {
                return Err("path data must start with a move".to_owned());
            }
            self.begin(self.start);
            return self.push(seg);
        };
        figure.segs.push(seg);
        self.at = seg.end();
        Ok(())
    }

    fn close(&mut self) -> Result<(), String> {
        let Some(mut figure) = self.current.take() else {
            return Err("a close command has nothing to close".to_owned());
        };
        // A line drawn back to the start by hand is the closing line.
        if let Some(Seg::Line(end)) = figure.segs.last()
            && end.distance(figure.start) < TINY
        {
            figure.segs.pop();
        }
        figure.closed = true;
        self.done.push(figure);
        self.at = self.start;
        self.cubic_control = None;
        self.quadratic_control = None;
        Ok(())
    }

    fn finish(mut self) -> Result<Vec<Fig>, String> {
        self.done.extend(self.current.take());
        if self.done.is_empty() {
            return Err("the path draws nothing".to_owned());
        }
        if self.done.iter().any(|figure| figure.segs.is_empty()) {
            return Err("a move is not followed by anything to draw".to_owned());
        }
        Ok(self.done)
    }
}

/// The control point opposite the previous one, or the current point when
/// the previous command had none.
fn mirrored(control: Option<Pt>, here: Pt) -> Pt {
    control.map_or(here, |control| control.towards(here, 2.0))
}

#[cfg(test)]
#[path = "pathdata_tests.rs"]
mod tests;
