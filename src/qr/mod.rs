//! QR code encoder: bytes in, a square of dark and light modules out.
//!
//! Byte mode only, which is what a link needs. The quiet zone, the light
//! border a reader expects around the symbol, is left to whoever draws it.

mod codewords;
mod gf;
mod layout;
mod mask;
mod tables;

#[cfg(test)]
mod reader;
#[cfg(test)]
mod reference;
#[cfg(test)]
mod tests;

use layout::Grid;

/// Light modules a reader expects on every side of the symbol.
pub const QUIET_ZONE: usize = 4;

/// How much damage a symbol can take, at the cost of room for data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// Recovers about 7% of the codewords.
    L,
    /// Recovers about 15%.
    M,
    /// Recovers about 25%.
    Q,
    /// Recovers about 30%.
    H,
}

/// The message does not fit in the largest symbol at this level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooLong;

/// A finished symbol, without quiet zone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Matrix {
    version: u8,
    mask: u8,
    size: usize,
    dark: Vec<bool>,
}

impl Matrix {
    /// Modules along one side.
    pub fn size(&self) -> usize {
        self.size
    }

    /// Whether the module in column `x`, row `y` is dark. Anything outside
    /// the symbol is light, like the quiet zone around it.
    pub fn is_dark(&self, x: usize, y: usize) -> bool {
        x < self.size && y < self.size && self.dark[y * self.size + x]
    }

    /// The symbol version, 1 to 40, which sets its size.
    pub fn version(&self) -> u8 {
        self.version
    }

    /// The mask pattern in use, 0 to 7.
    pub fn mask(&self) -> u8 {
        self.mask
    }
}

/// Encodes a message in the smallest symbol that holds it, with the mask
/// that reads best.
pub fn encode(message: &[u8], level: Level) -> Result<Matrix, TooLong> {
    let version = codewords::smallest_version(message.len(), level).ok_or(TooLong)?;
    Ok(build(message, level, version, None))
}

/// Builds the symbol for a message that fits this version. Without a mask
/// given, all eight are tried and the one with the lowest penalty wins.
fn build(message: &[u8], level: Level, version: u8, forced_mask: Option<u8>) -> Matrix {
    let data = codewords::data_codewords(message, version, level);
    let mut grid = Grid::new(version);
    grid.place(&codewords::with_error_correction(&data, version, level));

    let mask = forced_mask.unwrap_or_else(|| best_mask(&mut grid, level));
    grid.apply_mask(mask);
    grid.write_format(level, mask);
    Matrix {
        version,
        mask,
        size: grid.size(),
        dark: grid.into_modules(),
    }
}

/// Tries every mask on the grid and leaves it unmasked again. The first of
/// equally good masks wins.
fn best_mask(grid: &mut Grid, level: Level) -> u8 {
    let mut best = (0, u32::MAX);
    for candidate in 0..mask::MASKS {
        grid.apply_mask(candidate);
        grid.write_format(level, candidate);
        let penalty = mask::penalty(grid.size(), grid.modules());
        if penalty < best.1 {
            best = (candidate, penalty);
        }
        grid.apply_mask(candidate);
    }
    best.0
}
