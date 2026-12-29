//! The path data of an SVG `d` attribute, read into closed outlines.
//!
//! Supported: `M L H V C A Z` and their relative forms. That is what the
//! artwork of this project is written in; anything else is an error.

use super::SvgError;
use super::arc::{Arc, arc_steps};
use crate::geometry::{Point, Step};

/// One closed outline of a path: it starts at `start`, follows `steps` and
/// closes with a straight line back to `start`.
#[derive(Clone, Debug, PartialEq)]
pub struct Outline {
    pub start: Point,
    pub steps: Vec<Step>,
}

/// Reads path data. Subpaths that are left open are closed, as filling
/// does.
pub fn parse(d: &str) -> Result<Vec<Outline>, SvgError> {
    let mut reader = Reader { rest: d };
    let mut pen = Pen {
        done: Vec::new(),
        current: None,
        at: Point::new(0.0, 0.0),
    };
    while let Some(command) = reader.command()? {
        let mut command = command;
        loop {
            command = pen.apply(command, &mut reader)?;
            if !reader.at_number() {
                break;
            }
        }
    }
    Ok(pen.finish())
}

/// Draws the outlines as the commands come in.
struct Pen {
    done: Vec<Outline>,
    current: Option<Outline>,
    at: Point,
}

impl Pen {
    /// Applies one command with its numbers. Returns the command that more
    /// numbers after it stand for.
    fn apply(&mut self, command: char, reader: &mut Reader<'_>) -> Result<char, SvgError> {
        let relative = command.is_ascii_lowercase();
        match command.to_ascii_uppercase() {
            'M' => {
                let start = self.point(reader, relative)?;
                self.begin(start);
                return Ok(if relative { 'l' } else { 'L' });
            }
            'Z' => {
                // Whatever is drawn next without a new `M` starts where
                // this outline started.
                let start = self.outline()?.start;
                self.begin(start);
                if reader.at_number() {
                    return Err(SvgError::new("numbers after Z in path data"));
                }
            }
            'L' => {
                let end = self.point(reader, relative)?;
                self.line_to(end)?;
            }
            'H' => {
                let x = reader.number()? + if relative { self.at.x } else { 0.0 };
                self.line_to(Point::new(x, self.at.y))?;
            }
            'V' => {
                let y = reader.number()? + if relative { self.at.y } else { 0.0 };
                self.line_to(Point::new(self.at.x, y))?;
            }
            'C' => {
                let first = self.point(reader, relative)?;
                let second = self.point(reader, relative)?;
                let end = self.point(reader, relative)?;
                self.step(Step::Curve(first, second, end))?;
            }
            'A' => self.arc(reader, relative)?,
            other => {
                return Err(SvgError::new(format!(
                    "path command {other} is not supported"
                )));
            }
        }
        Ok(command)
    }

    fn arc(&mut self, reader: &mut Reader<'_>, relative: bool) -> Result<(), SvgError> {
        let arc = Arc {
            from: self.at,
            rx: reader.number()?,
            ry: reader.number()?,
            rotation: reader.number()?,
            large: reader.flag()?,
            sweep: reader.flag()?,
            to: self.point(reader, relative)?,
        };
        for step in arc_steps(&arc) {
            self.step(step)?;
        }
        Ok(())
    }

    fn point(&self, reader: &mut Reader<'_>, relative: bool) -> Result<Point, SvgError> {
        let x = reader.number()?;
        let y = reader.number()?;
        Ok(if relative {
            Point::new(self.at.x + x, self.at.y + y)
        } else {
            Point::new(x, y)
        })
    }

    fn begin(&mut self, start: Point) {
        self.done.extend(self.current.take());
        self.current = Some(Outline {
            start,
            steps: Vec::new(),
        });
        self.at = start;
    }

    fn outline(&mut self) -> Result<&mut Outline, SvgError> {
        self.current
            .as_mut()
            .ok_or_else(|| SvgError::new("path data must start with M"))
    }

    fn line_to(&mut self, end: Point) -> Result<(), SvgError> {
        self.step(Step::Line(end))
    }

    fn step(&mut self, step: Step) -> Result<(), SvgError> {
        self.outline()?.steps.push(step);
        self.at = step.end();
        Ok(())
    }

    /// The outlines that enclose something.
    fn finish(mut self) -> Vec<Outline> {
        self.done.extend(self.current.take());
        self.done.retain(|outline| !outline.steps.is_empty());
        self.done
    }
}

/// Takes commands, numbers and flags off the front of path data.
struct Reader<'a> {
    rest: &'a str,
}

impl Reader<'_> {
    fn skip_separators(&mut self) {
        self.rest = self
            .rest
            .trim_start_matches(|c: char| c.is_ascii_whitespace() || c == ',');
    }

    fn command(&mut self) -> Result<Option<char>, SvgError> {
        self.skip_separators();
        let Some(first) = self.rest.chars().next() else {
            return Ok(None);
        };
        if !first.is_ascii_alphabetic() {
            return Err(SvgError::new(format!(
                "expected a path command at: {}",
                self.rest
            )));
        }
        self.rest = &self.rest[1..];
        Ok(Some(first))
    }

    fn at_number(&mut self) -> bool {
        self.skip_separators();
        self.rest
            .starts_with(|c: char| c.is_ascii_digit() || matches!(c, '-' | '+' | '.'))
    }

    fn number(&mut self) -> Result<f32, SvgError> {
        self.skip_separators();
        let length = number_length(self.rest);
        let (text, rest) = self.rest.split_at(length);
        let value: f32 = text
            .parse()
            .map_err(|_| SvgError::new(format!("expected a number at: {}", self.rest)))?;
        if !value.is_finite() {
            return Err(SvgError::new(format!("{text} is too large")));
        }
        self.rest = rest;
        Ok(value)
    }

    /// The flags of an arc are one digit each, and may stand right against
    /// what follows.
    fn flag(&mut self) -> Result<bool, SvgError> {
        self.skip_separators();
        let flag = match self.rest.chars().next() {
            Some('0') => false,
            Some('1') => true,
            _ => {
                return Err(SvgError::new(format!(
                    "expected an arc flag at: {}",
                    self.rest
                )));
            }
        };
        self.rest = &self.rest[1..];
        Ok(flag)
    }
}

/// How many bytes at the front of `text` form one number: a sign, digits
/// with at most one point, and an exponent.
fn number_length(text: &str) -> usize {
    let bytes = text.as_bytes();
    let digits = |from: usize| {
        bytes[from..]
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .count()
    };
    let mut at = usize::from(matches!(bytes.first(), Some(b'-' | b'+')));
    at += digits(at);
    if bytes.get(at) == Some(&b'.') {
        at += 1 + digits(at + 1);
    }
    if matches!(bytes.get(at), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(bytes.get(at + 1), Some(b'-' | b'+')));
        let exponent = digits(at + 1 + sign);
        if exponent > 0 {
            at += 1 + sign + exponent;
        }
    }
    at
}

#[cfg(test)]
mod tests;
