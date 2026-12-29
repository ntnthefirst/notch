//! Reads one icon drawing. Only the part of SVG the family is drawn in is
//! understood; anything else is an error, never a guess.

use super::figure::{self, Fig, Pt, Seg};
use super::pathdata;
use super::stems;
use super::xml::{self, Element};

/// Half the stroke: lines must stay this far inside the grid, or their
/// round ends would be cut off.
const MARGIN: f64 = 0.875;
const GRID: f64 = 24.0;

/// What the root element of every drawing has to say, no more and no less.
const ROOT: [(&str, &str); 9] = [
    ("xmlns", "http://www.w3.org/2000/svg"),
    ("width", "24"),
    ("height", "24"),
    ("viewBox", "0 0 24 24"),
    ("fill", "none"),
    ("stroke", "currentColor"),
    ("stroke-width", "1.75"),
    ("stroke-linecap", "round"),
    ("stroke-linejoin", "round"),
];

/// The figures of one drawing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawing {
    /// Drawn as lines.
    pub stroke: Vec<Fig>,
    /// Filled. They are drawn as lines too, so a filled shape is exactly as
    /// large as its outline.
    pub fill: Vec<Fig>,
    /// The line that strikes the icon through, when it has one.
    pub slash: Option<(Pt, Pt)>,
}

pub fn read(text: &str) -> Result<Drawing, String> {
    let root = xml::parse(text)?;
    check_root(&root)?;
    let mut drawing = Drawing::default();
    for element in &root.children {
        add(element, &mut drawing).map_err(|error| format!("line {}: {error}", element.line))?;
    }
    if drawing.stroke.is_empty() && drawing.fill.is_empty() {
        return Err("the drawing is empty".to_owned());
    }
    Ok(drawing)
}

fn check_root(root: &Element) -> Result<(), String> {
    if root.name != "svg" {
        return Err(format!("the root is <{}>, not <svg>", root.name));
    }
    for (key, value) in ROOT {
        if root.attribute(key) != Some(value) {
            return Err(format!("the root must have {key}=\"{value}\""));
        }
    }
    match root
        .attributes
        .iter()
        .find(|(key, _)| !ROOT.iter().any(|(known, _)| known == key))
    {
        Some((key, _)) => Err(format!("the root may not have {key}")),
        None => Ok(()),
    }
}

fn add(element: &Element, drawing: &mut Drawing) -> Result<(), String> {
    // Cut where the curves turn, so that the corners of a figure are also
    // its outermost points.
    let figures: Vec<Fig> = shape(element)?.iter().map(stems::cut_at_turns).collect();
    if !element.children.is_empty() {
        return Err(format!("<{}> may not contain elements", element.name));
    }
    let own = geometry_attributes(&element.name);
    for (key, _) in &element.attributes {
        let key = key.as_str();
        if !own.contains(&key) && !["fill", "fill-rule", "class"].contains(&key) {
            return Err(format!("{key} is not supported on <{}>", element.name));
        }
    }
    for point in figures.iter().flat_map(Fig::corners) {
        let inside = |v: f64| (MARGIN..=GRID - MARGIN).contains(&v);
        if !inside(point.x) || !inside(point.y) {
            return Err(format!(
                "<{}> reaches {},{}: outside the grid, or too close to its edge for the stroke",
                element.name, point.x, point.y
            ));
        }
    }
    let filled = match element.attribute("fill") {
        None | Some("none") => false,
        Some("currentColor") => true,
        Some(other) => return Err(format!("fill=\"{other}\" is not supported")),
    };
    check_fill_rule(element, filled, &figures)?;
    match element.attribute("class") {
        None => {}
        Some("slash") => return add_slash(element, filled, &figures, drawing),
        Some(other) => return Err(format!("class=\"{other}\" is not supported")),
    }
    if filled {
        drawing.fill.extend(figures.iter().cloned());
    }
    drawing.stroke.extend(figures);
    Ok(())
}

fn check_fill_rule(element: &Element, filled: bool, figures: &[Fig]) -> Result<(), String> {
    let rule = element.attribute("fill-rule");
    if !matches!(rule, None | Some("evenodd")) || (rule.is_some() && !filled) {
        return Err("fill-rule is only supported as evenodd, on a filled element".to_owned());
    }
    if !filled {
        return Ok(());
    }
    if figures.iter().any(|figure| !figure.closed) {
        return Err(format!("a filled <{}> must be closed", element.name));
    }
    // Holes are cut by the even-odd rule in the app, so a drawing with
    // holes has to say the same, or a viewer would show it differently.
    if figures.len() > 1 && rule.is_none() {
        return Err("a filled path of several parts must have fill-rule=\"evenodd\"".to_owned());
    }
    Ok(())
}

fn add_slash(
    element: &Element,
    filled: bool,
    figures: &[Fig],
    drawing: &mut Drawing,
) -> Result<(), String> {
    let [figure] = figures else {
        return Err("the slash must be one line".to_owned());
    };
    let [Seg::Line(end)] = figure.segs[..] else {
        return Err("the slash must be one line".to_owned());
    };
    if element.name != "line" || filled || drawing.slash.is_some() {
        return Err("the slash must be the only <line class=\"slash\"> and not filled".to_owned());
    }
    drawing.slash = Some((figure.start, end));
    Ok(())
}

/// The attributes that describe the geometry of an element.
fn geometry_attributes(element: &str) -> &'static [&'static str] {
    match element {
        "path" => &["d"],
        "circle" => &["cx", "cy", "r"],
        "rect" => &["x", "y", "width", "height", "rx"],
        "line" => &["x1", "y1", "x2", "y2"],
        "polyline" => &["points"],
        _ => &[],
    }
}

/// The figures an element draws.
fn shape(element: &Element) -> Result<Vec<Fig>, String> {
    let value = |name: &str| number(element, name);
    Ok(match element.name.as_str() {
        "path" => pathdata::parse(element.attribute("d").ok_or("<path> has no d")?)?,
        "circle" => {
            let radius = positive(value("r")?, "r")?;
            vec![figure::circle(Pt::new(value("cx")?, value("cy")?), radius)]
        }
        "rect" => {
            let width = positive(value("width")?, "width")?;
            let height = positive(value("height")?, "height")?;
            let radius = match element.attribute("rx") {
                Some(_) => value("rx")?.clamp(0.0, width.min(height) / 2.0),
                None => 0.0,
            };
            vec![figure::rounded_rect(
                value("x")?,
                value("y")?,
                width,
                height,
                radius,
            )]
        }
        "line" => vec![Fig {
            start: Pt::new(value("x1")?, value("y1")?),
            segs: vec![Seg::Line(Pt::new(value("x2")?, value("y2")?))],
            closed: false,
        }],
        "polyline" => {
            let points = element
                .attribute("points")
                .ok_or("<polyline> has no points")?;
            vec![polyline(points)?]
        }
        other => return Err(format!("<{other}> is not supported")),
    })
}

fn number(element: &Element, name: &str) -> Result<f64, String> {
    let text = element
        .attribute(name)
        .ok_or_else(|| format!("<{}> has no {name}", element.name))?;
    match text.parse::<f64>() {
        Ok(value) if value.is_finite() => Ok(value),
        _ => Err(format!("{name}=\"{text}\" is not a number")),
    }
}

fn positive(value: f64, name: &str) -> Result<f64, String> {
    if value > 0.0 {
        Ok(value)
    } else {
        Err(format!("{name} must be larger than zero"))
    }
}

fn polyline(points: &str) -> Result<Fig, String> {
    let numbers = points
        .split(|c: char| c.is_ascii_whitespace() || c == ',')
        .filter(|part| !part.is_empty())
        .map(|part| match part.parse::<f64>() {
            Ok(value) if value.is_finite() => Ok(value),
            _ => Err(format!("{part:?} in points is not a number")),
        })
        .collect::<Result<Vec<f64>, String>>()?;
    if numbers.len() < 4 || numbers.len() % 2 != 0 {
        return Err("points must hold at least two pairs of numbers".to_owned());
    }
    let mut corners = numbers
        .chunks_exact(2)
        .map(|pair| Pt::new(pair[0], pair[1]));
    let start = corners.next().unwrap_or_default();
    Ok(Fig {
        start,
        segs: corners.map(Seg::Line).collect(),
        closed: false,
    })
}

#[cfg(test)]
#[path = "svg_tests.rs"]
mod tests;
