//! A reader and renderer for the small part of SVG the artwork of this
//! project is written in: filled paths, in one colour, in the colour of the
//! surrounding text (`currentColor`), or in a linear gradient.
//!
//! It exists so the logo can be drawn, compared and turned into icon files
//! without any tool outside the project. Whatever it does not support is an
//! error, never a silently different picture.

mod arc;
mod draw;
mod parse;
mod path;
mod xml;

use std::fmt;

pub use draw::Frame;
pub use parse::parse;
pub use path::Outline;

use crate::geometry::{Point, Size};
use crate::render::{FillRule, GradientStop};
use crate::theme::Color;

/// A drawing read from an SVG file.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawing {
    /// The corner of the drawing's own coordinates that maps to the top
    /// left of wherever it is drawn.
    pub origin: Point,
    /// The size of the drawing in its own coordinates.
    pub size: Size,
    /// Bottom to top.
    pub shapes: Vec<Shape>,
}

/// One filled path.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub outlines: Vec<Outline>,
    pub rule: FillRule,
    pub fill: Fill,
    /// From 0.0, invisible, to 1.0.
    pub opacity: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Fill {
    Solid(Color),
    /// `currentColor`: whoever draws the drawing chooses the colour.
    Ink,
    Linear(Gradient),
}

/// Colours that change along a line, in the coordinates of the drawing.
#[derive(Clone, Debug, PartialEq)]
pub struct Gradient {
    pub from: Point,
    pub to: Point,
    pub stops: Vec<GradientStop>,
}

/// Why a file could not be read as a drawing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SvgError(String);

impl SvgError {
    fn new(reason: impl Into<String>) -> Self {
        Self(reason.into())
    }
}

impl fmt::Display for SvgError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SvgError {}

impl From<SvgError> for std::io::Error {
    fn from(error: SvgError) -> Self {
        Self::new(std::io::ErrorKind::InvalidData, error)
    }
}
