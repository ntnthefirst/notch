//! The eight data masks and the penalty score that picks between them.

/// Number of mask patterns the specification defines.
pub const MASKS: u8 = 8;

// Penalty weights N1 to N4 from the specification.
const RUN_PENALTY: u32 = 3;
const BLOCK_PENALTY: u32 = 3;
const FINDER_PENALTY: u32 = 40;
const BALANCE_PENALTY: u32 = 10;

/// A run only counts from this length on.
const RUN_MINIMUM: usize = 5;

/// A finder pattern's 1:1:3:1:1 signature with four light modules after it,
/// and the same with the light modules in front.
const FINDER_LIKE: [[bool; 11]; 2] = [
    [
        true, false, true, true, true, false, true, false, false, false, false,
    ],
    [
        false, false, false, false, true, false, true, true, true, false, true,
    ],
];

/// Whether a mask flips the module in column `x`, row `y`.
pub fn flips(mask: u8, x: usize, y: usize) -> bool {
    match mask {
        0 => (x + y) % 2 == 0,
        1 => y % 2 == 0,
        2 => x % 3 == 0,
        3 => (x + y) % 3 == 0,
        4 => (x / 3 + y / 2) % 2 == 0,
        5 => x * y % 2 + x * y % 3 == 0,
        6 => (x * y % 2 + x * y % 3) % 2 == 0,
        _ => ((x + y) % 2 + x * y % 3) % 2 == 0,
    }
}

/// How hard a symbol is to read; lower is better. `dark` holds `size` rows
/// of `size` modules.
pub fn penalty(size: usize, dark: &[bool]) -> u32 {
    let mut total = blocks(size, dark) + balance(dark);
    let mut line = Vec::with_capacity(size);
    for index in 0..size {
        line.clear();
        line.extend(dark.iter().skip(index * size).take(size));
        total += runs(&line) + finder_like(&line);

        line.clear();
        line.extend(dark.iter().skip(index).step_by(size));
        total += runs(&line) + finder_like(&line);
    }
    total
}

/// Rule 1: five or more modules of one colour in a line.
fn runs(line: &[bool]) -> u32 {
    line.chunk_by(|a, b| a == b)
        .filter(|run| run.len() >= RUN_MINIMUM)
        .map(|run| RUN_PENALTY + (run.len() - RUN_MINIMUM) as u32)
        .sum()
}

/// Rule 3: anything in a line that a reader could take for a finder pattern.
fn finder_like(line: &[bool]) -> u32 {
    line.windows(FINDER_LIKE[0].len())
        .filter(|window| FINDER_LIKE.iter().any(|pattern| window == pattern))
        .count() as u32
        * FINDER_PENALTY
}

/// Rule 2: two by two blocks of one colour.
fn blocks(size: usize, dark: &[bool]) -> u32 {
    let at = |x: usize, y: usize| dark.get(y * size + x).copied();
    let mut found = 0;
    for y in 1..size {
        for x in 1..size {
            let colour = at(x, y);
            if at(x - 1, y) == colour && at(x, y - 1) == colour && at(x - 1, y - 1) == colour {
                found += 1;
            }
        }
    }
    found * BLOCK_PENALTY
}

/// Rule 4: how far the share of dark modules is from half, in steps of
/// five percent.
fn balance(dark: &[bool]) -> u32 {
    let total = dark.len();
    if total == 0 {
        return 0;
    }
    let dark_count = dark.iter().filter(|module| **module).count();
    let steps = (dark_count * 2).abs_diff(total) * 10 / total;
    steps as u32 * BALANCE_PENALTY
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(pattern: &str) -> Vec<bool> {
        pattern.chars().map(|c| c == '1').collect()
    }

    #[test]
    fn every_mask_matches_its_formula_in_the_specification() {
        // Row i and column j, as the specification writes them.
        let formulas: [fn(usize, usize) -> bool; 8] = [
            |i, j| (i + j) % 2 == 0,
            |i, _| i % 2 == 0,
            |_, j| j % 3 == 0,
            |i, j| (i + j) % 3 == 0,
            |i, j| ((i / 2) + (j / 3)) % 2 == 0,
            |i, j| (i * j) % 2 + (i * j) % 3 == 0,
            |i, j| ((i * j) % 2 + (i * j) % 3) % 2 == 0,
            |i, j| ((i + j) % 2 + (i * j) % 3) % 2 == 0,
        ];
        for (mask, formula) in formulas.iter().enumerate() {
            for row in 0..12 {
                for column in 0..12 {
                    assert_eq!(flips(mask as u8, column, row), formula(row, column));
                }
            }
        }
    }

    #[test]
    fn runs_score_three_plus_one_for_each_extra_module() {
        assert_eq!(runs(&line("1111")), 0);
        assert_eq!(runs(&line("11111")), 3);
        assert_eq!(runs(&line("0000000")), 5);
        assert_eq!(runs(&line("1111100000")), 6);
        assert_eq!(runs(&line("1010101010")), 0);
    }

    #[test]
    fn finder_like_patterns_score_forty_each() {
        assert_eq!(finder_like(&line("10111010000")), 40);
        assert_eq!(finder_like(&line("00001011101")), 40);
        // Light on both sides is found from either end.
        assert_eq!(finder_like(&line("000010111010000")), 80);
        // Three light modules are not enough.
        assert_eq!(finder_like(&line("0001011101000")), 0);
    }

    #[test]
    fn an_empty_symbol_gets_the_score_the_rules_add_up_to() {
        let size = 21;
        let dark = vec![false; size * size];
        // 42 lines with one run of 21, 400 blocks, and no dark modules at
        // all, which is ten steps of five percent away from half.
        let expected = 42 * (3 + 16) + 400 * 3 + 10 * 10;
        assert_eq!(penalty(size, &dark), expected);
    }

    #[test]
    fn a_checkerboard_is_almost_free() {
        let size = 21;
        let dark: Vec<bool> = (0..size * size).map(|index| index % 2 == 0).collect();
        // 221 of 441 modules are dark: within five percent of half.
        assert_eq!(penalty(size, &dark), 0);
    }
}
