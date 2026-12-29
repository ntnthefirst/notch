//! Adding lines to a TOML settings file and taking exactly those out
//! again, without rewriting anything else.
//!
//! This is not a TOML parser. It never moves or reformats the owner's
//! text: it puts one block at the very top, where keys of the root table
//! go, and one at the very end, where a new table can always start. To
//! know whether it may, it looks at the lines with a wide net: anything
//! that could be a key or table of the same name counts as one, and then
//! nothing is added.

/// Whether a line anywhere sets a key `name` that is not in a table of its
/// own, in any spelling. Lines inside a long text count too; that errs on
/// the side of leaving the file alone.
pub(super) fn has_key(text: &str, name: &str) -> bool {
    text.lines().any(|line| {
        let Some((key, _)) = line.split_once('=') else {
            return false;
        };
        first_part(key) == name
    })
}

/// Whether a table `[first.second]`, a table below it, or anything else
/// that could hold `first.second` exists, in any spelling.
pub(super) fn has_table(text: &str, first: &str, second: &str) -> bool {
    let mut plain_parent = false;
    let direct = text.lines().any(|line| {
        let line = line.trim_start();
        if let Some(header) = line.strip_prefix('[') {
            let header = header.trim_start_matches('[');
            let header = header.split(']').next().unwrap_or(header);
            let mut parts = header.split('.').map(unquoted);
            if parts.next() != Some(first) {
                return false;
            }
            let below = parts.next();
            plain_parent |= below.is_none();
            return below == Some(second);
        }
        // `first = { .. }` and `first.second.key = ..` reach the same
        // table without a header.
        line.split_once('=')
            .is_some_and(|(key, _)| first_part(key) == first)
    });
    // Under a plain `[first]`, a key `second` is that table too.
    direct || (plain_parent && has_key(text, second))
}

/// The first part of a possibly dotted, possibly quoted key.
fn first_part(key: &str) -> &str {
    unquoted(key.split('.').next().unwrap_or(key))
}

fn unquoted(part: &str) -> &str {
    let part = part.trim();
    part.strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .or_else(|| {
            part.strip_prefix('\'')
                .and_then(|rest| rest.strip_suffix('\''))
        })
        .unwrap_or(part)
}

/// Whether the text stops inside a text of several lines, so that what
/// is put after it would land in that text.
pub(super) fn ends_inside_text(text: &str) -> bool {
    #[derive(Clone, Copy, PartialEq)]
    enum In {
        Code,
        Comment,
        Basic,
        Literal,
        LongBasic,
        LongLiteral,
    }
    let mut state = In::Code;
    let mut rest = text;
    while let Some(character) = rest.chars().next() {
        let mut step = character.len_utf8();
        state = match state {
            In::Code if rest.starts_with("\"\"\"") => {
                step = 3;
                In::LongBasic
            }
            In::Code if rest.starts_with("'''") => {
                step = 3;
                In::LongLiteral
            }
            In::Code if character == '"' => In::Basic,
            In::Code if character == '\'' => In::Literal,
            In::Code if character == '#' => In::Comment,
            In::Comment | In::Basic | In::Literal if character == '\n' => In::Code,
            In::Basic | In::LongBasic if character == '\\' => {
                // Whatever is escaped is not a closing quote.
                step += rest[1..].chars().next().map_or(0, char::len_utf8);
                state
            }
            In::Basic if character == '"' => In::Code,
            In::Literal if character == '\'' => In::Code,
            In::LongBasic if rest.starts_with("\"\"\"") => {
                step = 3;
                In::Code
            }
            In::LongLiteral if rest.starts_with("'''") => {
                step = 3;
                In::Code
            }
            same => same,
        };
        rest = &rest[step..];
    }
    state == In::LongBasic || state == In::LongLiteral
}

/// A text as a TOML basic string, quotes included.
pub(super) fn quoted(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for character in text.chars() {
        match character {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            control if control.is_control() => {
                quoted.push_str(&format!("\\u{:04X}", u32::from(control)));
            }
            plain => quoted.push(plain),
        }
    }
    quoted.push('"');
    quoted
}

const BOM: char = '\u{feff}';

/// The line end the file uses.
pub(super) fn line_end(text: &str) -> &'static str {
    if text.contains("\r\n") { "\r\n" } else { "\n" }
}

/// Puts `top` before everything and `end` after everything. Gives the new
/// text and the pieces exactly as they went in, for [`remove`].
pub(super) fn add(text: &str, top: Option<&str>, end: Option<&str>) -> (String, Vec<String>) {
    let newline = line_end(text);
    let (bom, body) = match text.strip_prefix(BOM) {
        Some(body) => (true, body),
        None => (false, text),
    };
    let mut pieces = Vec::new();
    let mut result = String::new();
    if bom {
        result.push(BOM);
    }
    if let Some(top) = top {
        // A blank line sets the block apart from what was first before.
        let gap = if body.is_empty() { "" } else { newline };
        pieces.push(format!("{top}{gap}"));
        result.push_str(&pieces[0]);
    }
    result.push_str(body);
    if let Some(end) = end {
        let gap = match body {
            "" => String::new(),
            body if body.ends_with('\n') => newline.to_owned(),
            _ => format!("{newline}{newline}"),
        };
        let piece = format!("{gap}{end}");
        result.push_str(&piece);
        pieces.push(piece);
    }
    (result, pieces)
}

/// What [`remove`] did.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Removed {
    pub(super) text: String,
    pub(super) removed: usize,
    /// Pieces that are no longer there as written, or that the owner has
    /// built on. They stay.
    pub(super) kept: usize,
}

/// Takes the pieces out again, each only when it is still there exactly
/// as written, once.
pub(super) fn remove(text: &str, pieces: &[String]) -> Removed {
    let mut result = Removed {
        text: text.to_owned(),
        removed: 0,
        kept: 0,
    };
    for piece in pieces {
        let found: Vec<usize> = result
            .text
            .match_indices(piece.as_str())
            .map(|m| m.0)
            .collect();
        let &[at] = found.as_slice() else {
            result.kept += usize::from(!found.is_empty());
            continue;
        };
        let after = &result.text[at + piece.len()..];
        // Lines put right under a table of ours belong to that table.
        // Taking the table away would hand them to the one before it.
        if opens_table(piece) && !starts_new_table(after) {
            result.kept += 1;
            continue;
        }
        result.text.replace_range(at..at + piece.len(), "");
        result.removed += 1;
    }
    result
}

fn opens_table(piece: &str) -> bool {
    piece.lines().any(|line| line.trim_start().starts_with('['))
}

/// Whether the first thing in `rest` that is not blank or a comment is a
/// table header, or there is nothing at all.
fn starts_new_table(rest: &str) -> bool {
    rest.lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('#'))
        .is_none_or(|line| line.starts_with('['))
}

#[cfg(test)]
mod tests;
