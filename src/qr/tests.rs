//! Tests for the encoder as a whole: published tables, symbols from another
//! encoder, and a read-back of every size through the separate reader.

use super::reader::{self, ALIGNMENT, TOTAL_CODEWORDS};
use super::{Level, Matrix, TooLong, build, codewords, encode, layout, mask, reference, tables};

const LEVELS: [Level; 4] = [Level::L, Level::M, Level::Q, Level::H];

/// Bytes each version holds in byte mode, from the specification's capacity
/// table, for L, M, Q and H.
const BYTE_CAPACITY: [[usize; 40]; 4] = [
    [
        17, 32, 53, 78, 106, 134, 154, 192, 230, 271, 321, 367, 425, 458, 520, 586, 644, 718, 792,
        858, 929, 1003, 1091, 1171, 1273, 1367, 1465, 1528, 1628, 1732, 1840, 1952, 2068, 2188,
        2303, 2431, 2563, 2699, 2809, 2953,
    ],
    [
        14, 26, 42, 62, 84, 106, 122, 152, 180, 213, 251, 287, 331, 362, 412, 450, 504, 560, 624,
        666, 711, 779, 857, 911, 997, 1059, 1125, 1190, 1264, 1370, 1452, 1538, 1628, 1722, 1809,
        1911, 1989, 2099, 2213, 2331,
    ],
    [
        11, 20, 32, 46, 60, 74, 86, 108, 130, 151, 177, 203, 241, 258, 292, 322, 364, 394, 442,
        482, 509, 565, 611, 661, 715, 751, 805, 868, 908, 982, 1030, 1112, 1168, 1228, 1283, 1351,
        1423, 1499, 1579, 1663,
    ],
    [
        7, 14, 24, 34, 44, 58, 64, 84, 98, 119, 137, 155, 177, 194, 220, 250, 280, 310, 338, 382,
        403, 439, 461, 511, 535, 593, 625, 658, 698, 742, 790, 842, 898, 958, 983, 1051, 1093,
        1139, 1219, 1273,
    ],
];

/// The specification's table of format information, for L, M, Q and H with
/// masks 0 to 7 each.
const FORMAT_INFORMATION: [[&str; 8]; 4] = [
    [
        "111011111000100",
        "111001011110011",
        "111110110101010",
        "111100010011101",
        "110011000101111",
        "110001100011000",
        "110110001000001",
        "110100101110110",
    ],
    [
        "101010000010010",
        "101000100100101",
        "101111001111100",
        "101101101001011",
        "100010111111001",
        "100000011001110",
        "100111110010111",
        "100101010100000",
    ],
    [
        "011010101011111",
        "011000001101000",
        "011111100110001",
        "011101000000110",
        "010010010110100",
        "010000110000011",
        "010111011011010",
        "010101111101101",
    ],
    [
        "001011010001001",
        "001001110111110",
        "001110011100111",
        "001100111010000",
        "000011101100010",
        "000001001010101",
        "000110100001100",
        "000100000111011",
    ],
];

/// The specification's table of version information, versions 7 to 40.
const VERSION_INFORMATION: [u32; 34] = [
    0x07C94, 0x085BC, 0x09A99, 0x0A4D3, 0x0BBF6, 0x0C762, 0x0D847, 0x0E60D, 0x0F928, 0x10B78,
    0x1145D, 0x12A17, 0x13532, 0x149A6, 0x15683, 0x168C9, 0x177EC, 0x18EC4, 0x191E1, 0x1AFAB,
    0x1B08E, 0x1CC1A, 0x1D33F, 0x1ED75, 0x1F250, 0x209D5, 0x216F0, 0x228BA, 0x2379F, 0x24B0B,
    0x2542E, 0x26A64, 0x27541, 0x28C69,
];

/// A row of the specification's block table: version, level, error
/// correction codewords per block, then how many blocks hold how many data
/// codewords.
type BlockRow = (u8, Level, usize, &'static [(usize, usize)]);

const BLOCK_ROWS: [BlockRow; 10] = [
    (1, Level::M, 10, &[(1, 16)]),
    (5, Level::Q, 18, &[(2, 15), (2, 16)]),
    (5, Level::H, 22, &[(2, 11), (2, 12)]),
    (7, Level::M, 18, &[(4, 31)]),
    (8, Level::M, 22, &[(2, 38), (2, 39)]),
    (10, Level::M, 26, &[(4, 43), (1, 44)]),
    (14, Level::L, 30, &[(3, 115), (1, 116)]),
    (27, Level::Q, 30, &[(8, 23), (26, 24)]),
    (40, Level::L, 30, &[(19, 118), (6, 119)]),
    (40, Level::H, 30, &[(20, 15), (61, 16)]),
];

/// Repeatable bytes that cover every value.
fn noise(len: usize, seed: u32) -> Vec<u8> {
    let mut state = seed.wrapping_mul(2_654_435_761).wrapping_add(1);
    (0..len)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 24) as u8
        })
        .collect()
}

fn rows(matrix: &Matrix) -> Vec<String> {
    (0..matrix.size())
        .map(|y| {
            (0..matrix.size())
                .map(|x| if matrix.is_dark(x, y) { '1' } else { '0' })
                .collect()
        })
        .collect()
}

#[test]
fn symbol_sizes_match_the_specification() {
    for version in tables::MIN_VERSION..=tables::MAX_VERSION {
        let index = usize::from(version - 1);
        assert_eq!(tables::total_codewords(version), TOTAL_CODEWORDS[index]);
        assert_eq!(tables::alignment_centres(version), ALIGNMENT[index]);
    }
    assert_eq!(tables::size(1), 21);
    assert_eq!(tables::size(40), 177);
}

#[test]
fn byte_capacity_matches_the_specification() {
    for (level, capacities) in LEVELS.iter().zip(BYTE_CAPACITY) {
        let mut smaller = 0;
        for (index, capacity) in capacities.iter().enumerate() {
            let version = Some(index as u8 + 1);
            assert_eq!(codewords::smallest_version(*capacity, *level), version);
            assert_eq!(codewords::smallest_version(smaller + 1, *level), version);
            smaller = *capacity;
        }
    }
}

#[test]
fn block_structure_matches_the_specification() {
    for (version, level, ecc, groups) in BLOCK_ROWS {
        assert_eq!(tables::ecc_per_block(version, level), ecc);
        let blocks: usize = groups.iter().map(|(count, _)| count).sum();
        assert_eq!(tables::blocks(version, level), blocks);
        let data: usize = groups.iter().map(|(count, len)| count * len).sum();
        assert_eq!(tables::data_codewords(version, level), data);
    }
    // No block may be longer than the field allows.
    for level in LEVELS {
        for version in tables::MIN_VERSION..=tables::MAX_VERSION {
            let blocks = tables::blocks(version, level);
            assert!(tables::total_codewords(version).div_ceil(blocks) <= 255);
        }
    }
}

#[test]
fn format_information_matches_the_specification() {
    for (level, row) in LEVELS.iter().zip(FORMAT_INFORMATION) {
        for (mask, expected) in row.iter().enumerate() {
            let bits = format!("{:015b}", layout::format_bits(*level, mask as u8));
            assert_eq!(bits, *expected, "{level:?} mask {mask}");
        }
    }
}

#[test]
fn version_information_matches_the_specification() {
    for (version, expected) in (7..=40).zip(VERSION_INFORMATION) {
        assert_eq!(layout::version_bits(version), expected, "version {version}");
    }
}

#[test]
fn symbols_match_another_encoder_module_for_module() {
    for reference in &reference::ALL {
        let message = reference.message.as_bytes();
        let name = format!("{} at {:?}", reference.message, reference.level);
        let version = codewords::smallest_version(message.len(), reference.level);
        assert_eq!(version, Some(reference.version), "{name}");
        let matrix = build(
            message,
            reference.level,
            reference.version,
            Some(reference.mask),
        );
        assert_eq!(rows(&matrix), reference.rows, "{name}");
    }
}

/// Scores a mask the way the other encoder does: before the format
/// information, the version information and the dark module are drawn.
fn penalty_without_information(reference: &reference::Reference, candidate: u8) -> u32 {
    let message = reference.message.as_bytes();
    let matrix = build(message, reference.level, reference.version, Some(candidate));
    let size = matrix.size;
    let mut dark = matrix.dark;
    let mut clear = |x: usize, y: usize| dark[y * size + x] = false;
    // Around the top left finder, stepping over the timing patterns.
    for step in (0..9).filter(|step| *step != 6) {
        clear(8, step);
        clear(step, 8);
    }
    for step in 1..=8 {
        clear(8, size - step);
        clear(size - step, 8);
    }
    if reference.version >= 7 {
        for index in 0..18 {
            clear(size - 11 + index % 3, index / 3);
            clear(index / 3, size - 11 + index % 3);
        }
    }
    mask::penalty(size, &dark)
}

#[test]
fn masks_score_like_the_other_encoder() {
    // The two encoders may settle on different masks, because this one
    // scores the finished symbol. Scored the other encoder's way, the same
    // penalty rules have to lead to its choice.
    for reference in &reference::ALL {
        let penalties: Vec<u32> = (0..mask::MASKS)
            .map(|candidate| penalty_without_information(reference, candidate))
            .collect();
        let lowest = penalties.iter().min().unwrap();
        let chosen = penalties.iter().position(|penalty| penalty == lowest);
        assert_eq!(
            chosen,
            Some(usize::from(reference.mask)),
            "{}",
            reference.message
        );
    }
}

#[test]
fn the_other_encoders_symbols_read_back_too() {
    // Proves the reader itself against symbols this encoder did not make.
    for reference in &reference::ALL {
        let size = reference.rows.len();
        let dark = reference
            .rows
            .iter()
            .flat_map(|row| row.chars().map(|cell| cell == '1'))
            .collect();
        let matrix = Matrix {
            version: reference.version,
            mask: reference.mask,
            size,
            dark,
        };
        let reading = reader::read(&matrix).unwrap();
        assert_eq!(reading.message, reference.message.as_bytes());
        assert_eq!(reading.level, reference.level);
        assert_eq!(reading.mask, reference.mask);
    }
}

#[test]
fn every_version_and_level_reads_back() {
    for (level, capacities) in LEVELS.iter().zip(BYTE_CAPACITY) {
        for (index, capacity) in capacities.iter().enumerate() {
            let version = index as u8 + 1;
            let message = noise(*capacity, u32::from(version));
            // A fixed mask per symbol keeps this quick; the masks get their
            // own tests.
            let forced = version % mask::MASKS;
            let matrix = build(&message, *level, version, Some(forced));
            let reading = reader::read(&matrix).unwrap();
            assert_eq!(reading.version, version);
            assert_eq!(reading.level, *level);
            assert_eq!(reading.mask, forced);
            assert_eq!(reading.message, message, "version {version} {level:?}");
        }
    }
}

#[test]
fn symbols_with_a_chosen_mask_read_back() {
    for (level, len) in [
        (Level::L, 0),
        (Level::M, 49),
        (Level::Q, 300),
        (Level::H, 1273),
    ] {
        let message = noise(len, len as u32);
        let matrix = encode(&message, level).unwrap();
        let reading = reader::read(&matrix).unwrap();
        assert_eq!(reading.version, matrix.version());
        assert_eq!(reading.mask, matrix.mask());
        assert_eq!(reading.level, level);
        assert_eq!(reading.message, message);
    }
}

#[test]
fn every_mask_reads_back() {
    for version in [1, 2, 6, 7, 14, 21, 32] {
        let capacity = BYTE_CAPACITY[1][usize::from(version) - 1];
        // A few bytes short, so terminator and padding are in play.
        let message = noise(capacity - 3, u32::from(version));
        for forced in 0..mask::MASKS {
            let matrix = build(&message, Level::M, version, Some(forced));
            let reading = reader::read(&matrix).unwrap();
            assert_eq!(reading.mask, forced);
            assert_eq!(reading.message, message, "version {version} mask {forced}");
        }
    }
}

#[test]
fn the_chosen_mask_has_the_lowest_penalty() {
    for (seed, len) in [(1, 0), (2, 9), (3, 40), (4, 200), (5, 700)] {
        let message = noise(len, seed);
        let chosen = encode(&message, Level::M).unwrap();
        let penalties: Vec<u32> = (0..mask::MASKS)
            .map(|forced| {
                let matrix = build(&message, Level::M, chosen.version(), Some(forced));
                mask::penalty(matrix.size(), &matrix.dark)
            })
            .collect();
        let lowest = penalties.iter().min().unwrap();
        let first_lowest = penalties.iter().position(|penalty| penalty == lowest);
        assert_eq!(first_lowest, Some(usize::from(chosen.mask())));
    }
}

#[test]
fn a_two_hundred_character_link_fits_easily() {
    let link = format!("http://192.168.178.204:49731/{}/", "x".repeat(170));
    assert_eq!(link.len(), 200);
    let matrix = encode(link.as_bytes(), Level::M).unwrap();
    assert_eq!(matrix.version(), 10);
    assert_eq!(matrix.size(), 57);
    assert_eq!(reader::read(&matrix).unwrap().message, link.as_bytes());
}

#[test]
fn an_empty_message_is_a_valid_symbol() {
    let matrix = encode(b"", Level::H).unwrap();
    assert_eq!(matrix.version(), 1);
    assert!(reader::read(&matrix).unwrap().message.is_empty());
}

#[test]
fn a_message_beyond_the_largest_symbol_is_refused() {
    for (level, capacities) in LEVELS.iter().zip(BYTE_CAPACITY) {
        assert_eq!(encode(&vec![0; capacities[39] + 1], *level), Err(TooLong));
    }
    assert_eq!(encode(&vec![0; 1 << 20], Level::L), Err(TooLong));
    assert_eq!(
        encode(&vec![0; 2953], Level::L).map(|matrix| matrix.version()),
        Ok(40)
    );
}

#[test]
fn modules_outside_the_symbol_are_light() {
    let matrix = encode(b"Notch", Level::M).unwrap();
    let size = matrix.size();
    assert!(matrix.is_dark(0, 0));
    assert!(!matrix.is_dark(size, 0));
    assert!(!matrix.is_dark(0, size));
    assert!(!matrix.is_dark(usize::MAX, usize::MAX));
}

#[test]
fn the_reader_notices_damage() {
    let message = noise(30, 9);
    let good = encode(&message, Level::M).unwrap();
    let size = good.size();
    // A data module, a format module and a finder module.
    for (x, y) in [(size - 1, size - 1), (8, 0), (3, 3)] {
        let mut bad = good.clone();
        bad.dark[y * size + x] = !bad.dark[y * size + x];
        assert!(reader::read(&bad).is_err(), "flipped {x},{y}");
    }
}
