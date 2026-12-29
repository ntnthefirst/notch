//! Undoing how the bytes of a stream were packed. Only the tables of a
//! PDF are ever unpacked here; the pages themselves are copied as they
//! are.

use super::inflate;
use super::object::{Bad, Dict, Object};
use crate::theme::convert::INFLATE_MAX_BYTES;

/// The bytes of a stream as they were before packing.
pub fn decode(dict: &Dict, raw: &[u8]) -> Result<Vec<u8>, Bad> {
    let filter = match dict.get("Filter") {
        Some(Object::Array(filters)) => match filters.as_slice() {
            [] => None,
            [only] => Some(only),
            _ => return Err(Bad::Damaged),
        },
        other => other,
    };
    let Some(filter) = filter else {
        return Ok(raw.to_vec());
    };
    if !filter.is_name("FlateDecode") {
        return Err(Bad::Damaged);
    }
    let unpacked = inflate::zlib(raw, INFLATE_MAX_BYTES).ok_or(Bad::Damaged)?;
    let settings = match dict.get("DecodeParms") {
        Some(Object::Array(all)) => all.first().and_then(Object::as_dict),
        Some(settings) => settings.as_dict(),
        None => None,
    };
    match settings {
        Some(settings) => unpredict(unpacked, settings).ok_or(Bad::Damaged),
        None => Ok(unpacked),
    }
}

/// Undoes the row filter that makes tables of numbers pack better.
fn unpredict(data: Vec<u8>, settings: &Dict) -> Option<Vec<u8>> {
    let number = |key, default| match settings.get(key) {
        Some(value) => value.as_index(),
        None => Some(default),
    };
    let bits = number("Columns", 1)?
        .checked_mul(number("Colors", 1)?)?
        .checked_mul(number("BitsPerComponent", 8)?)?;
    let pixel_bits = number("Colors", 1)? * number("BitsPerComponent", 8)?;
    let (row, pixel) = (bits.div_ceil(8), pixel_bits.div_ceil(8).max(1));
    match number("Predictor", 1)? {
        1 => Some(data),
        10..=15 if row > 0 => unfilter_rows(&data, row, pixel),
        _ => None,
    }
}

/// The row filters of PNG: every row starts with a byte that says how
/// its bytes relate to the ones before and above.
fn unfilter_rows(data: &[u8], row: usize, pixel: usize) -> Option<Vec<u8>> {
    let mut out: Vec<u8> = Vec::with_capacity(data.len());
    for line in data.chunks(row + 1) {
        let (&kind, packed) = line.split_first()?;
        if packed.len() != row || kind > 4 {
            return None;
        }
        let start = out.len();
        for (at, &byte) in packed.iter().enumerate() {
            let left = if at >= pixel {
                out[start + at - pixel]
            } else {
                0
            };
            let above = |back: usize| match (start + at).checked_sub(row + back) {
                Some(place) if start >= row && at >= back => out[place],
                _ => 0,
            };
            let (up, up_left) = (above(0), above(pixel));
            let guess = match kind {
                0 => 0,
                1 => left,
                2 => up,
                3 => ((u16::from(left) + u16::from(up)) / 2) as u8,
                _ => paeth(left, up, up_left),
            };
            out.push(byte.wrapping_add(guess));
        }
    }
    Some(out)
}

/// Whichever of the three neighbours is nearest to their slope.
fn paeth(left: u8, up: u8, up_left: u8) -> u8 {
    let (a, b, c) = (i16::from(left), i16::from(up), i16::from(up_left));
    let estimate = a + b - c;
    let (da, db, dc) = (
        (estimate - a).abs(),
        (estimate - b).abs(),
        (estimate - c).abs(),
    );
    if da <= db && da <= dc {
        left
    } else if db <= dc {
        up
    } else {
        up_left
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::convert::pdf::lexer::Lexer;
    use crate::convert::pdf::parser;
    use crate::convert::pdf::testing::zlib_stored;

    fn dict(text: &[u8]) -> Dict {
        match parser::object(&mut Lexer::new(text, 0)).unwrap() {
            Object::Dict(dict) => dict,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn bytes_without_a_filter_stay_as_they_are() {
        assert_eq!(decode(&dict(b"<< >>"), b"plain").unwrap(), b"plain");
        assert_eq!(
            decode(&dict(b"<< /Filter [] >>"), b"plain").unwrap(),
            b"plain"
        );
    }

    #[test]
    fn flate_is_unpacked_and_other_filters_are_refused() {
        let packed = zlib_stored(b"some bytes");
        for text in [
            &b"<< /Filter /FlateDecode >>"[..],
            b"<< /Filter [/FlateDecode] >>",
        ] {
            assert_eq!(decode(&dict(text), &packed).unwrap(), b"some bytes");
        }
        let refused = [
            &b"<< /Filter /LZWDecode >>"[..],
            b"<< /Filter [/ASCIIHexDecode /FlateDecode] >>",
            b"<< /Filter /FlateDecode /DecodeParms << /Predictor 2 >> >>",
        ];
        for text in refused {
            assert_eq!(decode(&dict(text), &packed), Err(Bad::Damaged));
        }
        let broken = decode(&dict(b"<< /Filter /FlateDecode >>"), b"not packed");
        assert_eq!(broken, Err(Bad::Damaged));
    }

    #[test]
    fn every_row_filter_is_undone() {
        // Rows of three bytes, one byte per pixel.
        let rows: [(u8, [u8; 3]); 6] = [
            (0, [10, 20, 30]),
            (1, [1, 1, 1]),
            (2, [5, 5, 5]),
            (3, [4, 4, 4]),
            (4, [2, 3, 4]),
            (4, [0, 0, 0]),
        ];
        let packed: Vec<u8> = rows
            .iter()
            .flat_map(|(kind, row)| [*kind, row[0], row[1], row[2]])
            .collect();
        let plain = [
            [10, 20, 30],
            [1, 2, 3],
            [6, 7, 8],
            // The average of left and above, rounded down, is added.
            [7, 11, 13],
            // The nearest neighbour to left + above - above left.
            [9, 14, 18],
            [9, 14, 18],
        ];
        let settings = dict(b"<< /Predictor 12 /Columns 3 >>");
        assert_eq!(
            unpredict(packed.clone(), &settings).unwrap(),
            plain.concat()
        );
        // A last row that is too short, and a filter that does not exist.
        assert!(unpredict(packed[..packed.len() - 1].to_vec(), &settings).is_none());
        assert!(unpredict(vec![9, 0, 0, 0], &settings).is_none());
        // No row filter at all.
        let none = dict(b"<< /Predictor 1 /Columns 3 >>");
        assert_eq!(unpredict(vec![1, 2, 3], &none).unwrap(), [1, 2, 3]);
    }

    #[test]
    fn wide_pixels_look_a_whole_pixel_back() {
        let settings = dict(b"<< /Predictor 15 /Columns 2 /Colors 2 >>");
        let packed = vec![1, 1, 2, 3, 4];
        assert_eq!(unpredict(packed, &settings).unwrap(), [1, 2, 4, 6]);
    }
}
