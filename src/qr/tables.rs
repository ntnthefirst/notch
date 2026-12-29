//! Symbol sizes and error correction structure, from ISO/IEC 18004.

use super::Level;

pub const MIN_VERSION: u8 = 1;
pub const MAX_VERSION: u8 = 40;

/// Error correction codewords in every block, by level (L, M, Q, H) and then
/// by version, starting at version 1.
const ECC_PER_BLOCK: [[u8; 40]; 4] = [
    [
        7, 10, 15, 20, 26, 18, 20, 24, 30, 18, 20, 24, 26, 30, 22, 24, 28, 30, 28, 28, 28, 28, 30,
        30, 26, 28, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30,
    ],
    [
        10, 16, 26, 18, 24, 16, 18, 22, 22, 26, 30, 22, 22, 24, 24, 28, 28, 26, 26, 26, 26, 28, 28,
        28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28,
    ],
    [
        13, 22, 18, 26, 18, 24, 18, 22, 20, 24, 28, 26, 24, 20, 30, 24, 28, 28, 26, 30, 28, 30, 30,
        30, 30, 28, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30,
    ],
    [
        17, 28, 22, 16, 22, 28, 26, 26, 24, 28, 24, 28, 22, 24, 24, 30, 28, 28, 26, 28, 30, 24, 30,
        30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30,
    ],
];

/// Number of error correction blocks, indexed like [`ECC_PER_BLOCK`].
const BLOCKS: [[u8; 40]; 4] = [
    [
        1, 1, 1, 1, 1, 2, 2, 2, 2, 4, 4, 4, 4, 4, 6, 6, 6, 6, 7, 8, 8, 9, 9, 10, 12, 12, 12, 13,
        14, 15, 16, 17, 18, 19, 19, 20, 21, 22, 24, 25,
    ],
    [
        1, 1, 1, 2, 2, 4, 4, 4, 5, 5, 5, 8, 9, 9, 10, 10, 11, 13, 14, 16, 17, 17, 18, 20, 21, 23,
        25, 26, 28, 29, 31, 33, 35, 37, 38, 40, 43, 45, 47, 49,
    ],
    [
        1, 1, 2, 2, 4, 4, 6, 6, 8, 8, 8, 10, 12, 16, 12, 17, 16, 18, 21, 20, 23, 23, 25, 27, 29,
        34, 34, 35, 38, 40, 43, 45, 48, 51, 53, 56, 59, 62, 65, 68,
    ],
    [
        1, 1, 2, 4, 4, 4, 5, 6, 8, 8, 11, 11, 16, 16, 18, 16, 19, 21, 25, 25, 25, 34, 30, 32, 35,
        37, 40, 42, 45, 48, 51, 54, 57, 60, 63, 66, 70, 74, 77, 81,
    ],
];

const fn level_index(level: Level) -> usize {
    match level {
        Level::L => 0,
        Level::M => 1,
        Level::Q => 2,
        Level::H => 3,
    }
}

/// Clamps to a real version, so a table lookup can never go out of bounds.
fn version_index(version: u8) -> usize {
    usize::from(version.clamp(MIN_VERSION, MAX_VERSION) - 1)
}

/// Modules along one side of the symbol.
pub fn size(version: u8) -> usize {
    usize::from(version) * 4 + 17
}

/// Centres of the alignment patterns along either axis. Version 1 has none.
pub fn alignment_centres(version: u8) -> Vec<usize> {
    if version < 2 {
        return Vec::new();
    }
    let version = usize::from(version);
    let count = version / 7 + 2;
    // The patterns are spread evenly between the first and the last, at an
    // even spacing rounded up, and the uneven gap sits next to the first.
    let step = (version * 8 + count * 3 + 5) / (count * 4 - 4) * 2;
    let last = version * 4 + 10;
    let mut centres = vec![6];
    centres.extend((0..count - 1).rev().map(|index| last - index * step));
    centres
}

/// Modules that carry data and error correction, which is everything the
/// function patterns leave free.
fn raw_modules(version: u8) -> usize {
    let v = usize::from(version);
    let mut modules = (16 * v + 128) * v + 64;
    if v >= 2 {
        let align = v / 7 + 2;
        modules -= (25 * align - 10) * align - 55;
    }
    if v >= 7 {
        modules -= 36;
    }
    modules
}

/// Codewords in the symbol, data and error correction together.
pub fn total_codewords(version: u8) -> usize {
    raw_modules(version) / 8
}

pub fn blocks(version: u8, level: Level) -> usize {
    usize::from(BLOCKS[level_index(level)][version_index(version)])
}

pub fn ecc_per_block(version: u8, level: Level) -> usize {
    usize::from(ECC_PER_BLOCK[level_index(level)][version_index(version)])
}

/// Codewords left for the message once error correction has its share.
pub fn data_codewords(version: u8, level: Level) -> usize {
    total_codewords(version) - blocks(version, level) * ecc_per_block(version, level)
}
