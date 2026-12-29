//! From message bytes to the final codeword sequence: byte mode encoding,
//! padding, error correction blocks and their interleaving.

use super::tables::{self, MAX_VERSION, MIN_VERSION};
use super::{Level, gf};

/// Mode indicator for byte mode.
const BYTE_MODE: u32 = 0b0100;
const MODE_BITS: usize = 4;
/// The message ends with up to this many zero bits when there is room.
const TERMINATOR_BITS: usize = 4;
/// Filler codewords, alternating, for space the message leaves unused.
const PAD: [u8; 2] = [0xEC, 0x11];

/// Bits of the character count, which grows with the symbol.
fn count_bits(version: u8) -> usize {
    if version < 10 { 8 } else { 16 }
}

fn fits(len: usize, version: u8, level: Level) -> bool {
    let needed = MODE_BITS + count_bits(version) + len * 8;
    needed <= tables::data_codewords(version, level) * 8
}

/// The smallest version that holds a message of `len` bytes.
pub fn smallest_version(len: usize, level: Level) -> Option<u8> {
    (MIN_VERSION..=MAX_VERSION).find(|version| fits(len, *version, level))
}

/// A sequence of bits, most significant first, packed into bytes.
struct Bits {
    bytes: Vec<u8>,
    len: usize,
}

impl Bits {
    fn push(&mut self, value: u32, count: usize) {
        for shift in (0..count).rev() {
            if self.len % 8 == 0 {
                self.bytes.push(0);
            }
            if let Some(last) = self.bytes.last_mut() {
                *last |= (((value >> shift) & 1) as u8) << (7 - self.len % 8);
            }
            self.len += 1;
        }
    }
}

/// The data codewords for a message that fits this version: mode, length,
/// bytes, terminator and padding up to the full capacity.
pub fn data_codewords(message: &[u8], version: u8, level: Level) -> Vec<u8> {
    let capacity = tables::data_codewords(version, level);
    let mut bits = Bits {
        bytes: Vec::with_capacity(capacity),
        len: 0,
    };
    bits.push(BYTE_MODE, MODE_BITS);
    bits.push(message.len() as u32, count_bits(version));
    for byte in message {
        bits.push(u32::from(*byte), 8);
    }
    let terminator = TERMINATOR_BITS.min((capacity * 8).saturating_sub(bits.len));
    bits.push(0, terminator);

    let mut codewords = bits.bytes;
    let padding = capacity.saturating_sub(codewords.len());
    codewords.extend(PAD.iter().cycle().take(padding));
    codewords.truncate(capacity);
    codewords
}

/// Splits the data into blocks, gives each its error correction and weaves
/// the blocks together, so damage in one place is spread over all of them.
pub fn with_error_correction(data: &[u8], version: u8, level: Level) -> Vec<u8> {
    let blocks = tables::blocks(version, level);
    let ecc_len = tables::ecc_per_block(version, level);
    let total = tables::total_codewords(version);
    // When the codewords do not divide evenly, the last blocks hold one
    // data codeword more than the first ones.
    let short_data = total / blocks - ecc_len;
    let short_blocks = blocks - total % blocks;

    let generator = gf::generator(ecc_len);
    let mut parts = Vec::with_capacity(blocks);
    let mut rest = data;
    for index in 0..blocks {
        let len = short_data + usize::from(index >= short_blocks);
        let (block, tail) = rest.split_at(len.min(rest.len()));
        parts.push((block, gf::remainder(block, &generator)));
        rest = tail;
    }

    let mut woven = Vec::with_capacity(total);
    for column in 0..=short_data {
        woven.extend(parts.iter().filter_map(|(block, _)| block.get(column)));
    }
    for column in 0..ecc_len {
        woven.extend(parts.iter().filter_map(|(_, ecc)| ecc.get(column)));
    }
    woven
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_message_is_padded_to_the_capacity() {
        // Mode 0100, length 00000010, "hi", terminator, then filler.
        let codewords = data_codewords(b"hi", 1, Level::M);
        assert_eq!(codewords.len(), 16);
        assert_eq!(codewords[..4], [0x40, 0x26, 0x86, 0x90]);
        assert_eq!(codewords[4..8], [0xEC, 0x11, 0xEC, 0x11]);
    }

    #[test]
    fn a_message_that_fills_the_symbol_gets_a_shortened_terminator() {
        // 1-M holds 16 codewords: 12 bits of header leave room for 14 bytes
        // and exactly four terminator bits.
        let codewords = data_codewords(&[0xFF; 14], 1, Level::M);
        assert_eq!(codewords.len(), 16);
        assert_eq!(codewords[15], 0xF0);
        // 1-L holds 19 codewords and 17 bytes, with the same four bits left.
        assert_eq!(data_codewords(&[0xFF; 17], 1, Level::L).len(), 19);
    }

    #[test]
    fn large_symbols_use_a_sixteen_bit_length() {
        let message = vec![0x41; 300];
        let codewords = data_codewords(&message, 12, Level::L);
        // 0100, then 300 as sixteen bits: 0000 0001 0010 1100.
        assert_eq!(codewords[..3], [0x40, 0x12, 0xC4]);
    }

    #[test]
    fn blocks_of_unequal_length_are_woven_column_by_column() {
        // 5-Q: two blocks of 15 data codewords, then two of 16.
        let data: Vec<u8> = (0..62).collect();
        let woven = with_error_correction(&data, 5, Level::Q);
        assert_eq!(woven.len(), 134);
        assert_eq!(woven[..8], [0, 15, 30, 46, 1, 16, 31, 47]);
        // The last column only exists in the two long blocks.
        assert_eq!(woven[56..62], [14, 29, 44, 60, 45, 61]);
    }
}
