//! Colours written the way stylesheets write them: `#rgb`, `#rrggbb`,
//! `#rrggbbaa`, `rgb()`, `rgba()` and `hsl()`.

use crate::theme::clipboard::COLOUR_MAX_LENGTH;

const OPAQUE: u8 = 255;
const CHANNEL_MAX: f64 = 255.0;
const PERCENT_MAX: f64 = 100.0;
const HUE_TURN: f64 = 360.0;
/// A hue falls in one of six sectors of this many degrees.
const HUE_SECTOR: f64 = 60.0;

/// How a colour was written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notation {
    Hex,
    Rgb,
    Hsl,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colour {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    /// 255 is fully opaque.
    pub alpha: u8,
    pub notation: Notation,
}

impl Colour {
    /// The colour as `#rrggbb`, or `#rrggbbaa` when it is not opaque.
    pub fn hex(&self) -> String {
        let Self {
            red, green, blue, ..
        } = *self;
        if self.alpha == OPAQUE {
            format!("#{red:02x}{green:02x}{blue:02x}")
        } else {
            format!("#{red:02x}{green:02x}{blue:02x}{:02x}", self.alpha)
        }
    }

    /// The colour as `rgb(r, g, b)`, or `rgba(r, g, b, a)` when it is not
    /// opaque.
    pub fn rgb(&self) -> String {
        let Self {
            red, green, blue, ..
        } = *self;
        if self.alpha == OPAQUE {
            return format!("rgb({red}, {green}, {blue})");
        }
        let alpha = format!("{:.2}", f64::from(self.alpha) / CHANNEL_MAX);
        let alpha = alpha.trim_end_matches('0').trim_end_matches('.');
        format!("rgba({red}, {green}, {blue}, {alpha})")
    }
}

/// Reads a text that is one colour and nothing else. A semicolon at the
/// end, as copied from a stylesheet, is allowed.
pub fn parse(text: &str) -> Option<Colour> {
    let text = text.trim();
    let text = text.strip_suffix(';').map_or(text, str::trim_end);
    if text.len() > COLOUR_MAX_LENGTH {
        return None;
    }
    if let Some(digits) = text.strip_prefix('#') {
        return hex(digits);
    }
    let (name, rest) = text.split_once('(')?;
    let arguments = Arguments::split(rest.strip_suffix(')')?)?;
    match name.to_ascii_lowercase().as_str() {
        "rgb" | "rgba" => rgb(&arguments),
        "hsl" | "hsla" => hsl(&arguments),
        _ => None,
    }
}

fn hex(digits: &str) -> Option<Colour> {
    if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let nibbles: Vec<u8> = digits
        .chars()
        .filter_map(|c| c.to_digit(16))
        .filter_map(|digit| u8::try_from(digit).ok())
        .collect();
    let channels: Vec<u8> = match nibbles.len() {
        // Each digit of the short form stands for itself twice.
        3 => nibbles.iter().map(|nibble| nibble * 0x11).collect(),
        6 | 8 => nibbles
            .chunks_exact(2)
            .map(|pair| pair[0] * 0x10 + pair[1])
            .collect(),
        _ => return None,
    };
    Some(Colour {
        red: *channels.first()?,
        green: *channels.get(1)?,
        blue: *channels.get(2)?,
        alpha: channels.get(3).copied().unwrap_or(OPAQUE),
        notation: Notation::Hex,
    })
}

/// What stands between the brackets: three channels and maybe an alpha.
struct Arguments<'a> {
    channels: [&'a str; 3],
    alpha: Option<&'a str>,
}

impl<'a> Arguments<'a> {
    /// Splits both the classic form `1, 2, 3, 0.5` and the newer
    /// `1 2 3 / 50%`.
    fn split(inner: &'a str) -> Option<Self> {
        let (main, slash_alpha) = match inner.split_once('/') {
            Some((main, alpha)) => (main, Some(alpha.trim())),
            None => (inner, None),
        };
        let mut parts: Vec<&str> = if main.contains(',') {
            main.split(',').map(str::trim).collect()
        } else {
            main.split_whitespace().collect()
        };
        let alpha = match (parts.len(), slash_alpha) {
            (3, alpha) => alpha,
            (4, None) => parts.pop(),
            _ => return None,
        };
        Some(Self {
            channels: [parts[0], parts[1], parts[2]],
            alpha,
        })
    }

    fn alpha(&self) -> Option<u8> {
        let Some(text) = self.alpha else {
            return Some(OPAQUE);
        };
        let share = match text.strip_suffix('%') {
            Some(percent) => share(percent, PERCENT_MAX)?,
            None => share(text, 1.0)?,
        };
        Some(to_channel(share))
    }
}

fn rgb(arguments: &Arguments) -> Option<Colour> {
    let channel = |text: &str| {
        let share = match text.strip_suffix('%') {
            Some(percent) => share(percent, PERCENT_MAX)?,
            None => share(text, CHANNEL_MAX)?,
        };
        Some(to_channel(share))
    };
    Some(Colour {
        red: channel(arguments.channels[0])?,
        green: channel(arguments.channels[1])?,
        blue: channel(arguments.channels[2])?,
        alpha: arguments.alpha()?,
        notation: Notation::Rgb,
    })
}

fn hsl(arguments: &Arguments) -> Option<Colour> {
    let [hue, saturation, lightness] = arguments.channels;
    let hue = hue.strip_suffix("deg").unwrap_or(hue);
    let hue = match hue.strip_prefix('-') {
        Some(positive) => -number(positive)?,
        None => number(hue)?,
    };
    let saturation = share(saturation.strip_suffix('%')?, PERCENT_MAX)?;
    let lightness = share(lightness.strip_suffix('%')?, PERCENT_MAX)?;

    let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let sector = hue.rem_euclid(HUE_TURN) / HUE_SECTOR;
    let second = chroma * (1.0 - (sector % 2.0 - 1.0).abs());
    let (red, green, blue) = match sector {
        s if s < 1.0 => (chroma, second, 0.0),
        s if s < 2.0 => (second, chroma, 0.0),
        s if s < 3.0 => (0.0, chroma, second),
        s if s < 4.0 => (0.0, second, chroma),
        s if s < 5.0 => (second, 0.0, chroma),
        _ => (chroma, 0.0, second),
    };
    let lift = lightness - chroma / 2.0;
    Some(Colour {
        red: to_channel(red + lift),
        green: to_channel(green + lift),
        blue: to_channel(blue + lift),
        alpha: arguments.alpha()?,
        notation: Notation::Hsl,
    })
}

/// A plain decimal number: digits with at most one point. Nothing a
/// stylesheet would not write, so no exponent, sign or `inf`.
fn number(text: &str) -> Option<f64> {
    let plain = !text.is_empty()
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte == b'.')
        && text.bytes().any(|byte| byte.is_ascii_digit());
    if plain { text.parse().ok() } else { None }
}

/// `text` as a share of `full`, between 0 and 1. Values out of range are
/// refused rather than clamped: such a text is probably not a colour.
fn share(text: &str, full: f64) -> Option<f64> {
    let value = number(text)?;
    (value <= full).then_some(value / full)
}

fn to_channel(share: f64) -> u8 {
    // The share is between 0 and 1, so the product fits a byte.
    (share.clamp(0.0, 1.0) * CHANNEL_MAX).round() as u8
}

#[cfg(test)]
mod tests;
