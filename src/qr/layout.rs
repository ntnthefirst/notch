//! Where everything sits in the symbol: the fixed patterns a reader locks on
//! to, the format and version information, and the path the data follows.

use super::{Level, mask, tables};

/// Generator of the BCH code that protects the format information.
const FORMAT_GENERATOR: u32 = 0x537;
/// Keeps the format information from ever being all light.
const FORMAT_MASK: u32 = 0x5412;
const FORMAT_BITS: usize = 15;
/// Generator of the BCH code that protects the version information.
const VERSION_GENERATOR: u32 = 0x1F25;
const VERSION_BITS: usize = 18;
/// Versions below this one do not carry version information.
const FIRST_VERSION_WITH_INFO: u8 = 7;
/// The row and the column that hold the timing patterns.
const TIMING: usize = 6;

/// The fifteen format bits for a level and mask, error correction included.
pub fn format_bits(level: Level, mask: u8) -> u32 {
    let indicator = match level {
        Level::L => 0b01,
        Level::M => 0b00,
        Level::Q => 0b11,
        Level::H => 0b10,
    };
    let data = (indicator << 3) | u32::from(mask);
    let mut rest = data;
    for _ in 0..10 {
        rest = (rest << 1) ^ ((rest >> 9) * FORMAT_GENERATOR);
    }
    ((data << 10) | rest) ^ FORMAT_MASK
}

/// The eighteen version bits, error correction included.
pub fn version_bits(version: u8) -> u32 {
    let data = u32::from(version);
    let mut rest = data;
    for _ in 0..12 {
        rest = (rest << 1) ^ ((rest >> 11) * VERSION_GENERATOR);
    }
    (data << 12) | rest
}

/// A symbol under construction.
pub struct Grid {
    size: usize,
    dark: Vec<bool>,
    /// Modules that belong to a function pattern and never carry data.
    reserved: Vec<bool>,
}

impl Grid {
    /// An empty symbol with every function pattern drawn.
    pub fn new(version: u8) -> Self {
        let size = tables::size(version);
        let mut grid = Self {
            size,
            dark: vec![false; size * size],
            reserved: vec![false; size * size],
        };
        for index in 0..size {
            grid.set_function(TIMING, index, index % 2 == 0);
            grid.set_function(index, TIMING, index % 2 == 0);
        }
        let far = size as i32 - 4;
        for (x, y) in [(3, 3), (far, 3), (3, far)] {
            grid.draw_finder(x, y);
        }
        grid.draw_alignment(version);
        // Reserves the format area; the real bits follow once the mask is
        // known.
        grid.write_format(Level::M, 0);
        if version >= FIRST_VERSION_WITH_INFO {
            grid.write_version(version);
        }
        grid
    }

    pub fn size(&self) -> usize {
        self.size
    }

    pub fn modules(&self) -> &[bool] {
        &self.dark
    }

    pub fn into_modules(self) -> Vec<bool> {
        self.dark
    }

    fn set_function(&mut self, x: usize, y: usize, dark: bool) {
        if let Some(index) = self.index(x, y) {
            self.dark[index] = dark;
            self.reserved[index] = true;
        }
    }

    fn index(&self, x: usize, y: usize) -> Option<usize> {
        (x < self.size && y < self.size).then_some(y * self.size + x)
    }

    /// A finder pattern around its centre, with the light separator that
    /// surrounds it. Parts outside the symbol are skipped.
    fn draw_finder(&mut self, centre_x: i32, centre_y: i32) {
        for dy in -4..=4_i32 {
            for dx in -4..=4_i32 {
                let ring = dx.abs().max(dy.abs());
                let (x, y) = (centre_x + dx, centre_y + dy);
                if let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y)) {
                    self.set_function(x, y, ring != 2 && ring != 4);
                }
            }
        }
    }

    fn draw_alignment(&mut self, version: u8) {
        let centres = tables::alignment_centres(version);
        let last = centres.len().saturating_sub(1);
        for (row, centre_y) in centres.iter().enumerate() {
            for (column, centre_x) in centres.iter().enumerate() {
                // Three corners already hold a finder pattern.
                let on_finder =
                    (row == 0 && (column == 0 || column == last)) || (row == last && column == 0);
                if on_finder {
                    continue;
                }
                for y in centre_y - 2..=centre_y + 2 {
                    for x in centre_x - 2..=centre_x + 2 {
                        let ring = x.abs_diff(*centre_x).max(y.abs_diff(*centre_y));
                        self.set_function(x, y, ring != 1);
                    }
                }
            }
        }
    }

    /// Writes both copies of the format information, and the module beside
    /// the lower copy that is always dark.
    pub fn write_format(&mut self, level: Level, mask: u8) {
        let bits = format_bits(level, mask);
        let size = self.size;
        for index in 0..FORMAT_BITS {
            let dark = (bits >> index) & 1 == 1;
            // First copy, around the top left finder, stepping over the
            // timing patterns.
            let (x, y) = match index {
                0..=5 => (8, index),
                6 => (8, 7),
                7 => (8, 8),
                8 => (7, 8),
                _ => (14 - index, 8),
            };
            self.set_function(x, y, dark);
            // Second copy, split over the other two finders.
            let (x, y) = if index < 8 {
                (size - 1 - index, 8)
            } else {
                (8, size - 15 + index)
            };
            self.set_function(x, y, dark);
        }
        self.set_function(8, size - 8, true);
    }

    /// Writes both copies of the version information, beside the top right
    /// and the bottom left finder.
    fn write_version(&mut self, version: u8) {
        let bits = version_bits(version);
        for index in 0..VERSION_BITS {
            let dark = (bits >> index) & 1 == 1;
            let long = self.size - 11 + index % 3;
            let short = index / 3;
            self.set_function(long, short, dark);
            self.set_function(short, long, dark);
        }
    }

    /// Lays the codewords along the data path: two columns at a time, from
    /// the bottom right, snaking up and down and skipping function modules.
    pub fn place(&mut self, codewords: &[u8]) {
        let mut bit = 0;
        let mut upward = true;
        let mut right = self.size - 1;
        loop {
            for step in 0..self.size {
                let y = if upward { self.size - 1 - step } else { step };
                for x in [right, right - 1] {
                    let index = y * self.size + x;
                    if self.reserved[index] {
                        continue;
                    }
                    // Modules past the last codeword are remainder bits and
                    // stay light.
                    let byte = codewords.get(bit / 8).copied().unwrap_or(0);
                    self.dark[index] = (byte >> (7 - bit % 8)) & 1 == 1;
                    bit += 1;
                }
            }
            upward = !upward;
            // The vertical timing pattern takes a whole column of its own.
            right = match right {
                1 => break,
                8 => 5,
                _ => right - 2,
            };
        }
    }

    /// Flips the data modules a mask selects. Applying the same mask again
    /// restores them.
    pub fn apply_mask(&mut self, mask: u8) {
        for y in 0..self.size {
            for x in 0..self.size {
                let index = y * self.size + x;
                if !self.reserved[index] && mask::flips(mask, x, y) {
                    self.dark[index] = !self.dark[index];
                }
            }
        }
    }
}
