//! From the tags of an SVG file to a [`Drawing`].

use super::xml::{self, Kind, Tag};
use super::{Drawing, Fill, Gradient, Shape, SvgError, path};
use crate::geometry::{Point, Size};
use crate::render::{FillRule, GradientStop};
use crate::theme::Color;

/// Reads an SVG file.
pub fn parse(text: &str) -> Result<Drawing, SvgError> {
    let mut builder = Builder::default();
    for tag in xml::tags(text)? {
        builder.tag(&tag)?;
    }
    let (origin, size) = builder
        .view
        .ok_or_else(|| SvgError::new("there is no <svg> element"))?;
    Ok(Drawing {
        origin,
        size,
        shapes: builder.shapes,
    })
}

#[derive(Default)]
struct Builder {
    view: Option<(Point, Size)>,
    /// Finished gradients, by id.
    gradients: Vec<(String, Gradient)>,
    /// The gradient whose stops are being read.
    open: Option<(String, Gradient)>,
    shapes: Vec<Shape>,
}

impl Builder {
    fn tag(&mut self, tag: &Tag<'_>) -> Result<(), SvgError> {
        match (tag.name, tag.kind) {
            ("svg", Kind::Open) => self.view = Some(view_box(tag)?),
            ("svg" | "defs", _) => {}
            ("linearGradient", Kind::Open) => self.open = Some(gradient(tag)?),
            ("linearGradient", Kind::Close) => self.gradients.extend(self.open.take()),
            ("stop", Kind::Empty) => {
                let (_, gradient) = self
                    .open
                    .as_mut()
                    .ok_or_else(|| SvgError::new("<stop> outside a gradient"))?;
                gradient.stops.push(stop(tag)?);
            }
            ("path", Kind::Empty) => self.shapes.extend(self.shape(tag)?),
            (name, _) => {
                return Err(SvgError::new(format!("<{name}> is not supported")));
            }
        }
        Ok(())
    }

    /// The shape a `<path>` draws, or nothing when it is not filled.
    fn shape(&self, tag: &Tag<'_>) -> Result<Option<Shape>, SvgError> {
        tag.only(&["d", "fill", "fill-rule", "fill-opacity"])?;
        let fill = match tag.need("fill")? {
            "none" => return Ok(None),
            "currentColor" => Fill::Ink,
            other => match other
                .strip_prefix("url(#")
                .and_then(|rest| rest.strip_suffix(')'))
            {
                Some(id) => Fill::Linear(self.gradient(id)?),
                None => Fill::Solid(color(other)?),
            },
        };
        let rule = match tag.get("fill-rule") {
            None | Some("nonzero") => FillRule::NonZero,
            Some("evenodd") => FillRule::EvenOdd,
            Some(other) => {
                return Err(SvgError::new(format!("fill-rule {other} is not known")));
            }
        };
        Ok(Some(Shape {
            outlines: path::parse(tag.need("d")?)?,
            rule,
            fill,
            opacity: tag.get("fill-opacity").map_or(Ok(1.0), unit)?,
        }))
    }

    fn gradient(&self, id: &str) -> Result<Gradient, SvgError> {
        self.gradients
            .iter()
            .find(|(known, _)| known == id)
            .map(|(_, gradient)| gradient.clone())
            .ok_or_else(|| SvgError::new(format!("gradient {id} is not defined before its use")))
    }
}

fn view_box(tag: &Tag<'_>) -> Result<(Point, Size), SvgError> {
    tag.only(&["xmlns", "viewBox", "width", "height"])?;
    let numbers: Vec<f32> = tag
        .need("viewBox")?
        .split([' ', ','])
        .filter(|part| !part.is_empty())
        .map(number)
        .collect::<Result<_, _>>()?;
    match numbers[..] {
        [x, y, width, height] if width > 0.0 && height > 0.0 => {
            Ok((Point::new(x, y), Size::new(width, height)))
        }
        _ => Err(SvgError::new("viewBox must be four numbers with a size")),
    }
}

fn gradient(tag: &Tag<'_>) -> Result<(String, Gradient), SvgError> {
    tag.only(&["id", "x1", "y1", "x2", "y2", "gradientUnits"])?;
    // The default unit, a share of the bounding box of the shape, needs
    // that box worked out. The artwork gives plain coordinates instead.
    if tag.need("gradientUnits")? != "userSpaceOnUse" {
        return Err(SvgError::new("gradientUnits must be userSpaceOnUse"));
    }
    let coordinate = |name| tag.need(name).and_then(number);
    Ok((
        tag.need("id")?.to_owned(),
        Gradient {
            from: Point::new(coordinate("x1")?, coordinate("y1")?),
            to: Point::new(coordinate("x2")?, coordinate("y2")?),
            stops: Vec::new(),
        },
    ))
}

fn stop(tag: &Tag<'_>) -> Result<GradientStop, SvgError> {
    tag.only(&["offset", "stop-color", "stop-opacity"])?;
    let opacity = tag.get("stop-opacity").map_or(Ok(1.0), unit)?;
    Ok(GradientStop {
        offset: unit(tag.need("offset")?)?,
        color: Color {
            a: opacity,
            ..color(tag.need("stop-color")?)?
        },
    })
}

fn number(text: &str) -> Result<f32, SvgError> {
    text.trim()
        .parse()
        .ok()
        .filter(|value: &f32| value.is_finite())
        .ok_or_else(|| SvgError::new(format!("{text} is not a number")))
}

/// A number from 0 to 1.
fn unit(text: &str) -> Result<f32, SvgError> {
    number(text).and_then(|value| {
        if (0.0..=1.0).contains(&value) {
            Ok(value)
        } else {
            Err(SvgError::new(format!("{text} is not between 0 and 1")))
        }
    })
}

/// A colour written as `#rgb` or `#rrggbb`.
fn color(text: &str) -> Result<Color, SvgError> {
    let bad = || SvgError::new(format!("{text} is not a colour this reader knows"));
    let digits = text.strip_prefix('#').ok_or_else(bad)?;
    if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(bad());
    }
    let value = u32::from_str_radix(digits, 16).map_err(|_| bad())?;
    let channel = |shift: u32, bits: u32| {
        let part = (value >> shift) & ((1 << bits) - 1);
        // A single digit stands for the same digit twice: `f` is `ff`.
        (if bits == 4 { part * 17 } else { part }) as u8
    };
    match digits.len() {
        3 => Ok(Color::rgb(channel(8, 4), channel(4, 4), channel(0, 4))),
        6 => Ok(Color::rgb(channel(16, 8), channel(8, 8), channel(0, 8))),
        _ => Err(bad()),
    }
}

#[cfg(test)]
mod tests;
