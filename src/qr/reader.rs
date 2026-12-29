//! A reader for finished symbols, used only by the tests.
//!
//! It shares no layout code or arithmetic with the encoder: positions, the
//! data path, the mask formulas and the field are written out again from the
//! specification, so a mistake in the encoder is not repeated here. Only
//! the error correction block counts come from the encoder's tables, and
//! those are checked against published figures in the tests.

use super::{Level, Matrix, tables};

pub struct Reading {
    pub version: u8,
    pub level: Level,
    pub mask: u8,
    pub message: Vec<u8>,
}

/// Codewords per version, from the specification's table of symbol sizes.
pub const TOTAL_CODEWORDS: [usize; 40] = [
    26, 44, 70, 100, 134, 172, 196, 242, 292, 346, 404, 466, 532, 581, 655, 733, 815, 901, 991,
    1085, 1156, 1258, 1364, 1474, 1588, 1706, 1828, 1921, 2051, 2185, 2323, 2465, 2611, 2761, 2876,
    3034, 3196, 3362, 3532, 3706,
];

/// Alignment pattern centres per version, from the specification's annex.
pub const ALIGNMENT: [&[usize]; 40] = [
    &[],
    &[6, 18],
    &[6, 22],
    &[6, 26],
    &[6, 30],
    &[6, 34],
    &[6, 22, 38],
    &[6, 24, 42],
    &[6, 26, 46],
    &[6, 28, 50],
    &[6, 30, 54],
    &[6, 32, 58],
    &[6, 34, 62],
    &[6, 26, 46, 66],
    &[6, 26, 48, 70],
    &[6, 26, 50, 74],
    &[6, 30, 54, 78],
    &[6, 30, 56, 82],
    &[6, 30, 58, 86],
    &[6, 34, 62, 90],
    &[6, 28, 50, 72, 94],
    &[6, 26, 50, 74, 98],
    &[6, 30, 54, 78, 102],
    &[6, 28, 54, 80, 106],
    &[6, 32, 58, 84, 110],
    &[6, 30, 58, 86, 114],
    &[6, 34, 62, 90, 118],
    &[6, 26, 50, 74, 98, 122],
    &[6, 30, 54, 78, 102, 126],
    &[6, 26, 52, 78, 104, 130],
    &[6, 30, 56, 82, 108, 134],
    &[6, 34, 60, 86, 112, 138],
    &[6, 30, 58, 86, 114, 142],
    &[6, 34, 62, 90, 118, 146],
    &[6, 30, 54, 78, 102, 126, 150],
    &[6, 24, 50, 76, 102, 128, 154],
    &[6, 28, 54, 80, 106, 132, 158],
    &[6, 32, 58, 84, 110, 136, 162],
    &[6, 26, 54, 82, 110, 138, 166],
    &[6, 30, 58, 86, 114, 142, 170],
];

const FINDER: [&str; 7] = [
    "1111111", "1000001", "1011101", "1011101", "1011101", "1000001", "1111111",
];
const ALIGNMENT_PATTERN: [&str; 5] = ["11111", "10001", "10101", "10001", "11111"];

/// Reads a symbol back, checking every fixed part on the way.
pub fn read(matrix: &Matrix) -> Result<Reading, String> {
    let size = matrix.size();
    if size < 21 || (size - 17) % 4 != 0 {
        return Err(format!("{size} is not a symbol size"));
    }
    let version = (size - 17) / 4;
    check_fixed_patterns(matrix, version)?;
    let (level, mask) = read_format(matrix)?;
    if version >= 7 {
        check_version(matrix, version)?;
    }

    let codewords = read_codewords(matrix, version, mask)?;
    let ecc = tables::ecc_per_block(version as u8, level);
    let blocks = unweave(&codewords, tables::blocks(version as u8, level), ecc);
    let mut data = Vec::new();
    for (index, block) in blocks.iter().enumerate() {
        if !is_codeword(block, ecc) {
            return Err(format!("block {index} fails its error correction check"));
        }
        data.extend_from_slice(&block[..block.len() - ecc]);
    }
    Ok(Reading {
        version: version as u8,
        level,
        mask,
        message: parse_byte_mode(&data, version)?,
    })
}

fn alignment_centres(version: usize) -> Vec<(usize, usize)> {
    let axis = ALIGNMENT[version - 1];
    let last = axis.last().copied().unwrap_or(0);
    let mut centres = Vec::new();
    for y in axis {
        for x in axis {
            if ![(6, 6), (last, 6), (6, last)].contains(&(*x, *y)) {
                centres.push((*x, *y));
            }
        }
    }
    centres
}

fn expect_pattern(matrix: &Matrix, left: usize, top: usize, rows: &[&str]) -> Result<(), String> {
    for (dy, row) in rows.iter().enumerate() {
        for (dx, cell) in row.chars().enumerate() {
            if matrix.is_dark(left + dx, top + dy) != (cell == '1') {
                return Err(format!("pattern at {left},{top} is damaged"));
            }
        }
    }
    Ok(())
}

fn check_fixed_patterns(matrix: &Matrix, version: usize) -> Result<(), String> {
    let size = matrix.size();
    for (left, top) in [(0, 0), (size - 7, 0), (0, size - 7)] {
        expect_pattern(matrix, left, top, &FINDER)?;
    }
    // The separators: a light line along the inner sides of each finder.
    for step in 0..8 {
        let light = [
            (7, step),
            (step, 7),
            (size - 8, step),
            (size - 1 - step, 7),
            (7, size - 1 - step),
            (step, size - 8),
        ];
        if light.iter().any(|(x, y)| matrix.is_dark(*x, *y)) {
            return Err("a separator is not light".to_owned());
        }
    }
    for along in 8..size - 8 {
        let dark = along % 2 == 0;
        if matrix.is_dark(along, 6) != dark || matrix.is_dark(6, along) != dark {
            return Err("a timing pattern is damaged".to_owned());
        }
    }
    if !matrix.is_dark(8, size - 8) {
        return Err("the dark module is missing".to_owned());
    }
    for (x, y) in alignment_centres(version) {
        expect_pattern(matrix, x - 2, y - 2, &ALIGNMENT_PATTERN)?;
    }
    Ok(())
}

/// Remainder of a polynomial over GF(2) divided by a generator, both given
/// as bit patterns.
fn bch_remainder(mut word: u32, generator: u32) -> u32 {
    let degree = 31 - generator.leading_zeros();
    for shift in (0..=31 - degree).rev() {
        if word & (1 << (shift + degree)) != 0 {
            word ^= generator << shift;
        }
    }
    word
}

fn read_format(matrix: &Matrix) -> Result<(Level, u8), String> {
    let size = matrix.size();
    // Bit 14 first, as the specification's figure numbers them.
    let mut near = vec![
        (0, 8),
        (1, 8),
        (2, 8),
        (3, 8),
        (4, 8),
        (5, 8),
        (7, 8),
        (8, 8),
    ];
    near.extend([(8, 7), (8, 5), (8, 4), (8, 3), (8, 2), (8, 1), (8, 0)]);
    let mut far: Vec<(usize, usize)> = (1..=7).map(|step| (8, size - step)).collect();
    far.extend((1..=8).rev().map(|step| (size - step, 8)));

    let word = |cells: &[(usize, usize)]| {
        cells.iter().fold(0_u32, |word, (x, y)| {
            (word << 1) | u32::from(matrix.is_dark(*x, *y))
        })
    };
    let first = word(&near);
    if first != word(&far) {
        return Err("the two copies of the format information differ".to_owned());
    }
    let plain = first ^ 0b101_0100_0001_0010;
    if bch_remainder(plain, 0b101_0011_0111) != 0 {
        return Err("the format information fails its check".to_owned());
    }
    let level = match plain >> 13 {
        0b01 => Level::L,
        0b00 => Level::M,
        0b11 => Level::Q,
        _ => Level::H,
    };
    Ok((level, ((plain >> 10) & 0b111) as u8))
}

fn check_version(matrix: &Matrix, version: usize) -> Result<(), String> {
    let size = matrix.size();
    let mut upper = 0_u32;
    let mut lower = 0_u32;
    // Bit 17 first: the block of six by three modules, read backwards.
    for bit in (0..18).rev() {
        let (long, short) = (size - 11 + bit % 3, bit / 3);
        upper = (upper << 1) | u32::from(matrix.is_dark(long, short));
        lower = (lower << 1) | u32::from(matrix.is_dark(short, long));
    }
    if upper != lower {
        return Err("the two copies of the version information differ".to_owned());
    }
    if bch_remainder(upper, 0b1_1111_0010_0101) != 0 {
        return Err("the version information fails its check".to_owned());
    }
    if (upper >> 12) as usize != version {
        return Err("the version information names another version".to_owned());
    }
    Ok(())
}

fn is_function(x: usize, y: usize, size: usize, centres: &[(usize, usize)]) -> bool {
    let corner = (x < 9 && y < 9) || (x >= size - 8 && y < 9) || (x < 9 && y >= size - 8);
    let timing = x == 6 || y == 6;
    let version_info = size >= 45 && ((x >= size - 11 && y < 6) || (y >= size - 11 && x < 6));
    let alignment = centres
        .iter()
        .any(|(cx, cy)| x.abs_diff(*cx) <= 2 && y.abs_diff(*cy) <= 2);
    corner || timing || version_info || alignment
}

/// The specification's mask conditions, with `i` the row and `j` the column.
fn mask_condition(mask: u8, i: usize, j: usize) -> bool {
    match mask {
        0b000 => (i + j) % 2 == 0,
        0b001 => i % 2 == 0,
        0b010 => j % 3 == 0,
        0b011 => (i + j) % 3 == 0,
        0b100 => ((i / 2) + (j / 3)) % 2 == 0,
        0b101 => (i * j) % 2 + (i * j) % 3 == 0,
        0b110 => ((i * j) % 2 + (i * j) % 3) % 2 == 0,
        _ => ((i + j) % 2 + (i * j) % 3) % 2 == 0,
    }
}

fn read_codewords(matrix: &Matrix, version: usize, mask: u8) -> Result<Vec<u8>, String> {
    let size = matrix.size();
    let centres = alignment_centres(version);
    let mut bits = Vec::new();
    let mut column = size as isize - 1;
    let mut going_up = true;
    while column > 0 {
        if column == 6 {
            column -= 1;
        }
        for step in 0..size {
            let y = if going_up { size - 1 - step } else { step };
            for x in [column as usize, column as usize - 1] {
                if !is_function(x, y, size, &centres) {
                    bits.push(matrix.is_dark(x, y) != mask_condition(mask, y, x));
                }
            }
        }
        going_up = !going_up;
        column -= 2;
    }

    let total = TOTAL_CODEWORDS[version - 1];
    if bits.len() / 8 != total {
        return Err(format!(
            "{} data modules, expected {total} codewords",
            bits.len()
        ));
    }
    if bits[total * 8..].iter().any(|bit| *bit) {
        return Err("the remainder bits are not zero".to_owned());
    }
    Ok(bits[..total * 8]
        .chunks(8)
        .map(|byte| {
            byte.iter()
                .fold(0, |value, bit| (value << 1) | u8::from(*bit))
        })
        .collect())
}

/// Undoes the weaving: one block per entry, data first, then its error
/// correction.
fn unweave(codewords: &[u8], count: usize, ecc: usize) -> Vec<Vec<u8>> {
    let data_total = codewords.len() - count * ecc;
    let longer = data_total % count;
    let data_len = |block: usize| data_total / count + usize::from(block >= count - longer);
    let mut blocks = vec![Vec::new(); count];
    let mut next = codewords.iter().copied();
    for column in 0..=data_total / count {
        for (index, block) in blocks.iter_mut().enumerate() {
            if column < data_len(index) {
                block.extend(next.next());
            }
        }
    }
    for _ in 0..ecc {
        for block in &mut blocks {
            block.extend(next.next());
        }
    }
    blocks
}

/// Whether a block is a valid Reed-Solomon codeword: it must evaluate to
/// zero at every root of the generator. Uses power tables, where the
/// encoder shifts and adds.
fn is_codeword(block: &[u8], ecc: usize) -> bool {
    let mut power = [0_u8; 255];
    let mut log = [0_usize; 256];
    let mut value = 1_u16;
    for (exponent, slot) in power.iter_mut().enumerate() {
        *slot = value as u8;
        log[value as usize] = exponent;
        value <<= 1;
        if value > 0xFF {
            value ^= 0x11D;
        }
    }
    (0..ecc).all(|root| {
        let sum = block.iter().fold(0_u8, |sum, coefficient| {
            let shifted = if sum == 0 {
                0
            } else {
                power[(log[sum as usize] + root) % 255]
            };
            shifted ^ coefficient
        });
        sum == 0
    })
}

fn parse_byte_mode(data: &[u8], version: usize) -> Result<Vec<u8>, String> {
    let bit = |index: usize| (data[index / 8] >> (7 - index % 8)) & 1;
    let number = |from: usize, count: usize| {
        (from..from + count).fold(0_usize, |n, i| (n << 1) | bit(i) as usize)
    };
    if number(0, 4) != 0b0100 {
        return Err("the symbol is not in byte mode".to_owned());
    }
    let count_bits = if version < 10 { 8 } else { 16 };
    let len = number(4, count_bits);
    let start = 4 + count_bits;
    let end = start + len * 8;
    if end > data.len() * 8 {
        return Err("the length does not fit the symbol".to_owned());
    }
    let message = (0..len)
        .map(|index| number(start + index * 8, 8) as u8)
        .collect();

    // After the message: zero bits up to a byte boundary, at least four when
    // there is room, then the two filler codewords in turn.
    let padding_start = (end + 4).min(data.len() * 8).div_ceil(8);
    if (end..padding_start * 8).any(|index| bit(index) != 0) {
        return Err("the terminator is not zero".to_owned());
    }
    let filler = [0xEC, 0x11];
    let mut padded = data[padding_start..].iter().zip(filler.iter().cycle());
    if padded.any(|(found, expected)| found != expected) {
        return Err("the padding is wrong".to_owned());
    }
    Ok(message)
}
