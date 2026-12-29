//! The table that says where every object of a PDF is: at the end of
//! the file, as text or as a stream, and one more for every time the
//! file was saved again.

use std::collections::{HashMap, HashSet};

use super::filter;
use super::lexer::{Lexer, Token};
use super::object::{Bad, Dict, Object};
use super::parser;
use crate::theme::convert::PDF_TAIL_WINDOW;

/// Where an object is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    /// Nowhere: the number is not in use.
    Free,
    /// At this place in the file.
    At(usize),
    /// Packed with others in the stream with this number.
    Packed { stream: u32, index: usize },
}

#[derive(Debug, Default)]
pub struct Table {
    pub entries: HashMap<u32, Entry>,
    /// The table at the end of the file that names the first object.
    pub trailer: Dict,
    /// Whether the contents are encrypted.
    pub locked: bool,
}

pub fn read(data: &[u8]) -> Result<Table, Bad> {
    let mut table = Table::default();
    let mut trailer = None;
    let mut seen = HashSet::new();
    let mut next = Some(last_table(data)?);
    // The newest table comes first, and what it says about an object
    // stands; older tables only add what it leaves out.
    while let Some(offset) = next {
        if !seen.insert(offset) {
            return Err(Bad::Damaged);
        }
        let dict = section(data, offset, &mut table.entries)?;
        // A file for old and new readers keeps part of its table in a
        // stream beside the text.
        if let Some(beside) = dict.get("XRefStm").and_then(Object::as_index) {
            section(data, beside, &mut table.entries)?;
        }
        next = dict.get("Prev").and_then(Object::as_index);
        table.locked |= dict.has("Encrypt");
        trailer.get_or_insert(dict);
    }
    table.trailer = trailer.ok_or(Bad::Damaged)?;
    Ok(table)
}

/// The place of the newest table, which the end of the file names.
fn last_table(data: &[u8]) -> Result<usize, Bad> {
    const MARK: &[u8] = b"startxref";
    let from = data.len().saturating_sub(PDF_TAIL_WINDOW);
    let found = data[from..]
        .windows(MARK.len())
        .rposition(|window| window == MARK);
    let after = from + found.ok_or(Bad::Damaged)? + MARK.len();
    match Lexer::new(data, after).token()? {
        Token::Integer(offset) => usize::try_from(offset).map_err(|_| Bad::Damaged),
        _ => Err(Bad::Damaged),
    }
}

/// Reads the table at `offset` and returns the table of values with it.
fn section(data: &[u8], offset: usize, entries: &mut HashMap<u32, Entry>) -> Result<Dict, Bad> {
    let mut lexer = Lexer::new(data, offset);
    lexer.skip_space();
    let rest = data.get(lexer.at..).ok_or(Bad::Damaged)?;
    if rest.starts_with(b"xref") {
        lexer.at += 4;
        as_text(&mut lexer, entries)
    } else {
        as_stream(data, lexer.at, entries)
    }
}

fn as_text(lexer: &mut Lexer, entries: &mut HashMap<u32, Entry>) -> Result<Dict, Bad> {
    loop {
        let first = match lexer.token()? {
            Token::Word(b"trailer") => break,
            Token::Integer(first) => u32::try_from(first).map_err(|_| Bad::Damaged)?,
            _ => return Err(Bad::Damaged),
        };
        let Token::Integer(count) = lexer.token()? else {
            return Err(Bad::Damaged);
        };
        // A count that is too high runs into the end of the file.
        for index in 0..u32::try_from(count).map_err(|_| Bad::Damaged)? {
            let (offset, _generation, kind) = (lexer.token()?, lexer.token()?, lexer.token()?);
            let entry = match (offset, kind) {
                (Token::Integer(offset), Token::Word(b"n")) => {
                    Entry::At(usize::try_from(offset).map_err(|_| Bad::Damaged)?)
                }
                (Token::Integer(_), Token::Word(b"f")) => Entry::Free,
                _ => return Err(Bad::Damaged),
            };
            let number = first.checked_add(index).ok_or(Bad::Damaged)?;
            entries.entry(number).or_insert(entry);
        }
    }
    match parser::object(lexer)? {
        Object::Dict(dict) => Ok(dict),
        _ => Err(Bad::Damaged),
    }
}

fn as_stream(data: &[u8], offset: usize, entries: &mut HashMap<u32, Entry>) -> Result<Dict, Bad> {
    let (_, object) = parser::numbered(data, offset, &|_| None)?;
    let Object::Stream(dict, range) = object else {
        return Err(Bad::Damaged);
    };
    let rows = filter::decode(&dict, &data[range])?;
    let widths = match dict.get("W") {
        Some(Object::Array(widths)) if widths.len() == 3 => widths,
        _ => return Err(Bad::Damaged),
    };
    let width = |at: usize| widths[at].as_index().filter(|&width| width <= 8);
    let (kind, second, third) = (
        width(0).ok_or(Bad::Damaged)?,
        width(1).ok_or(Bad::Damaged)?,
        width(2).ok_or(Bad::Damaged)?,
    );
    if kind + second + third == 0 {
        return Err(Bad::Damaged);
    }
    let mut rows = rows.chunks_exact(kind + second + third);
    for (first, count) in ranges(&dict)? {
        // A range that claims more rows than there are simply ends.
        for (index, row) in (0..count).zip(rows.by_ref()) {
            let (kind_bytes, rest) = row.split_at(kind);
            let (second_bytes, third_bytes) = rest.split_at(second);
            let entry = match (kind == 0, number(kind_bytes)) {
                (true, _) | (false, 1) => Entry::At(number(second_bytes)),
                (false, 2) => Entry::Packed {
                    stream: u32::try_from(number(second_bytes)).map_err(|_| Bad::Damaged)?,
                    index: number(third_bytes),
                },
                _ => Entry::Free,
            };
            let index = u32::try_from(index).map_err(|_| Bad::Damaged)?;
            let number = first.checked_add(index).ok_or(Bad::Damaged)?;
            entries.entry(number).or_insert(entry);
        }
    }
    Ok(dict)
}

/// Which object numbers the rows of a table stream are about, as the
/// first number and the count of each run.
fn ranges(dict: &Dict) -> Result<Vec<(u32, usize)>, Bad> {
    let Some(index) = dict.get("Index") else {
        let size = dict.get("Size").and_then(Object::as_index);
        return Ok(vec![(0, size.ok_or(Bad::Damaged)?)]);
    };
    let Object::Array(values) = index else {
        return Err(Bad::Damaged);
    };
    let pair = |pair: &[Object]| {
        let first = pair[0]
            .as_index()
            .and_then(|first| u32::try_from(first).ok());
        Some((first?, pair.get(1)?.as_index()?))
    };
    let pairs: Option<Vec<_>> = values.chunks(2).map(pair).collect();
    pairs.ok_or(Bad::Damaged)
}

/// A number of up to eight bytes, highest byte first.
fn number(bytes: &[u8]) -> usize {
    let value = bytes
        .iter()
        .fold(0_u64, |value, &byte| value << 8 | u64::from(byte));
    usize::try_from(value).unwrap_or(usize::MAX)
}
