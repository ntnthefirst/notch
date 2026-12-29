//! Folds text for comparing: lower case, without diacritics.
//!
//! The table covers the Latin letters of European languages. Other
//! scripts are only lowered, which is all they need to be found.

use std::ops::Range;

/// Appends the folded form of `text` to `out`.
pub(super) fn fold_into(text: &str, out: &mut String) {
    if text.is_ascii() {
        // Most of what is copied: nothing to strip, and no character
        // changes its length.
        let start = out.len();
        out.push_str(text);
        out[start..].make_ascii_lowercase();
        return;
    }
    for c in text.chars() {
        fold_char(c, out);
    }
}

fn fold_char(c: char, out: &mut String) {
    if c.is_ascii() {
        out.push(c.to_ascii_lowercase());
        return;
    }
    // Lowering can yield a letter and a loose mark, as for the dotted
    // capital I of Turkish; the mark then falls away like any other.
    for lower in c.to_lowercase() {
        if is_combining_mark(lower) {
            continue;
        }
        match plain(lower) {
            Some(letters) => out.push_str(letters),
            None => out.push(lower),
        }
    }
}

/// A diacritic that stands as a character of its own after its letter.
fn is_combining_mark(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36f}')
}

/// The plain letters for a lower-case letter with a diacritic, and for
/// the ligatures that are typed as two letters.
fn plain(c: char) -> Option<&'static str> {
    Some(match c {
        'à'..='å' | 'ā' | 'ă' | 'ą' => "a",
        'æ' => "ae",
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => "c",
        'ð' | 'ď' | 'đ' => "d",
        'è'..='ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => "e",
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => "g",
        'ĥ' | 'ħ' => "h",
        'ì'..='ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => "i",
        'ĳ' => "ij",
        'ĵ' => "j",
        'ķ' => "k",
        'ĺ' | 'ļ' | 'ľ' | 'ŀ' | 'ł' => "l",
        'ñ' | 'ń' | 'ņ' | 'ň' => "n",
        'ò'..='ö' | 'ø' | 'ō' | 'ŏ' | 'ő' => "o",
        'œ' => "oe",
        'ŕ' | 'ŗ' | 'ř' => "r",
        'ś' | 'ŝ' | 'ş' | 'š' | 'ș' => "s",
        'ß' => "ss",
        'ţ' | 'ť' | 'ŧ' | 'ț' => "t",
        'þ' => "th",
        'ù'..='ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => "u",
        'ŵ' => "w",
        'ý' | 'ÿ' | 'ŷ' => "y",
        'ź' | 'ż' | 'ž' => "z",
        _ => return None,
    })
}

/// Maps ranges of a folded text back onto the text it was folded from, in
/// rising order and with ranges that touch joined into one.
///
/// A range that ends inside the fold of one character, as `s` does in the
/// `ss` of a sharp s, takes the whole character. Marks that follow the
/// last letter of a range belong to it, so a highlight never splits a
/// letter from its accent.
pub(super) fn origins(text: &str, mut folded: Vec<Range<usize>>) -> Vec<Range<usize>> {
    folded.sort_by_key(|range| range.start);
    // Up to its first character outside ASCII a text and its fold run in
    // step, so the walk can start where the first range does.
    let in_step = text
        .bytes()
        .position(|byte| !byte.is_ascii())
        .unwrap_or(text.len());
    let skip = folded.first().map_or(0, |first| first.start.min(in_step));
    let mut mapped: Vec<Option<Range<usize>>> = vec![None; folded.len()];
    let mut scratch = String::new();
    let mut folded_at = skip;
    for (offset, c) in text[skip..].char_indices() {
        let at = skip + offset;
        let folded_len = if c.is_ascii() {
            1
        } else {
            scratch.clear();
            fold_char(c, &mut scratch);
            scratch.len()
        };
        let next = at + c.len_utf8();
        let span = folded_at..folded_at + folded_len;
        let mut open = false;
        for (range, mapped) in folded.iter().zip(&mut mapped) {
            if span.is_empty() {
                // A mark: it extends every range that ended just here.
                if let Some(origin) = mapped.as_mut().filter(|origin| origin.end == at) {
                    origin.end = next;
                    open = true;
                }
            } else if range.start < span.end && span.start < range.end {
                let start = mapped.as_ref().map_or(at, |origin| origin.start);
                *mapped = Some(start..next);
                open = true;
            }
            open |= range.end > span.end;
        }
        if !open {
            break;
        }
        folded_at = span.end;
    }
    join(mapped.into_iter().flatten())
}

fn join(ranges: impl Iterator<Item = Range<usize>>) -> Vec<Range<usize>> {
    let mut joined: Vec<Range<usize>> = Vec::new();
    for range in ranges {
        match joined.last_mut() {
            Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
            _ => joined.push(range),
        }
    }
    joined
}
