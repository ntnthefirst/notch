//! Unpacking of deflate data (RFC 1951) in its zlib wrapping (RFC 1950),
//! which is how a PDF stores its tables of objects.

const LENGTH_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LENGTH_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DISTANCE_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DISTANCE_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];
/// The order in which the lengths of the code-length code are stored.
const ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];
const END_OF_BLOCK: u16 = 256;
const LONGEST_CODE: usize = 15;

/// Unpacks zlib data into at most `limit` bytes. `None` when the data is
/// not sound or holds more than that.
pub fn zlib(data: &[u8], limit: usize) -> Option<Vec<u8>> {
    let (&method, &flags) = (data.first()?, data.get(1)?);
    let checked = (u16::from(method) << 8 | u16::from(flags)) % 31 == 0;
    let preset_dictionary = flags & 0x20 != 0;
    if method & 0x0F != 8 || !checked || preset_dictionary {
        return None;
    }
    // The checksum after the data is left alone: files with a wrong or
    // missing one are common, and every reader shows them.
    inflate(&data[2..], limit)
}

fn inflate(data: &[u8], limit: usize) -> Option<Vec<u8>> {
    let mut bits = Bits::new(data);
    let mut out = Vec::new();
    loop {
        let last = bits.take(1)? == 1;
        match bits.take(2)? {
            0 => stored(&mut bits, &mut out, limit)?,
            1 => {
                let (literals, distances) = fixed_codes()?;
                packed(&mut bits, &mut out, limit, &literals, &distances)?;
            }
            2 => {
                let (literals, distances) = sent_codes(&mut bits)?;
                packed(&mut bits, &mut out, limit, &literals, &distances)?;
            }
            _ => return None,
        }
        if last {
            return Some(out);
        }
    }
}

/// The input, read a few bits at a time, lowest bit first.
struct Bits<'a> {
    data: &'a [u8],
    at: usize,
    hold: u32,
    held: u32,
}

impl<'a> Bits<'a> {
    const fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            at: 0,
            hold: 0,
            held: 0,
        }
    }

    /// The next `count` bits, at most sixteen.
    fn take(&mut self, count: u32) -> Option<u32> {
        while self.held < count {
            let byte = *self.data.get(self.at)?;
            self.at += 1;
            self.hold |= u32::from(byte) << self.held;
            self.held += 8;
        }
        let value = self.hold & ((1 << count) - 1);
        self.hold >>= count;
        self.held -= count;
        Some(value)
    }
}

/// A block that was stored as it is.
fn stored(bits: &mut Bits, out: &mut Vec<u8>, limit: usize) -> Option<()> {
    // Such a block starts on a whole byte.
    (bits.hold, bits.held) = (0, 0);
    let header = bits.data.get(bits.at..bits.at + 4)?;
    let length = u16::from_le_bytes([header[0], header[1]]);
    let inverse = u16::from_le_bytes([header[2], header[3]]);
    if length != !inverse {
        return None;
    }
    let from = bits.at + 4;
    let bytes = bits.data.get(from..from + usize::from(length))?;
    if out.len() + bytes.len() > limit {
        return None;
    }
    out.extend_from_slice(bytes);
    bits.at = from + bytes.len();
    Some(())
}

/// A prefix code, as the number of codes of each length and the symbols
/// in the order of their codes.
struct Code {
    counts: [u16; LONGEST_CODE + 1],
    symbols: Vec<u16>,
}

impl Code {
    fn new(lengths: &[u8]) -> Option<Self> {
        let mut counts = [0_u16; LONGEST_CODE + 1];
        for &length in lengths {
            counts[usize::from(length)] += 1;
        }
        // More codes of a length than there is room for cannot be read.
        let mut room = 1_i32;
        for &count in &counts[1..] {
            room = room * 2 - i32::from(count);
            if room < 0 {
                return None;
            }
        }
        let mut next = [0_u16; LONGEST_CODE + 1];
        for length in 1..LONGEST_CODE {
            next[length + 1] = next[length] + counts[length];
        }
        let mut symbols = vec![0_u16; lengths.len()];
        for (symbol, &length) in lengths.iter().enumerate() {
            if length != 0 {
                let slot = &mut next[usize::from(length)];
                symbols[usize::from(*slot)] = symbol as u16;
                *slot += 1;
            }
        }
        Some(Self { counts, symbols })
    }

    fn read(&self, bits: &mut Bits) -> Option<u16> {
        let (mut code, mut first, mut index) = (0_i32, 0_i32, 0_i32);
        for &count in &self.counts[1..] {
            code |= bits.take(1)? as i32;
            let count = i32::from(count);
            if code - count < first {
                return self.symbols.get((index + code - first) as usize).copied();
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        None
    }
}

/// The codes every reader knows, for blocks that do not bring their own.
fn fixed_codes() -> Option<(Code, Code)> {
    let mut lengths = [8_u8; 288];
    lengths[144..256].fill(9);
    lengths[256..280].fill(7);
    Some((Code::new(&lengths)?, Code::new(&[5; 30])?))
}

/// The codes a block brings along, themselves packed with a third code.
fn sent_codes(bits: &mut Bits) -> Option<(Code, Code)> {
    let literals = bits.take(5)? as usize + 257;
    let distances = bits.take(5)? as usize + 1;
    let sent = bits.take(4)? as usize + 4;
    if literals > 286 || distances > 30 {
        return None;
    }
    let mut order_lengths = [0_u8; 19];
    for &position in &ORDER[..sent] {
        order_lengths[position] = bits.take(3)? as u8;
    }
    let order = Code::new(&order_lengths)?;

    let mut lengths: Vec<u8> = Vec::with_capacity(literals + distances);
    while lengths.len() < literals + distances {
        let (value, times) = match order.read(bits)? {
            symbol @ 0..=15 => (symbol as u8, 1),
            16 => (*lengths.last()?, 3 + bits.take(2)?),
            17 => (0, 3 + bits.take(3)?),
            _ => (0, 11 + bits.take(7)?),
        };
        lengths.extend((0..times).map(|_| value));
    }
    if lengths.len() > literals + distances || lengths[usize::from(END_OF_BLOCK)] == 0 {
        return None;
    }
    let (literal_lengths, distance_lengths) = lengths.split_at(literals);
    Some((Code::new(literal_lengths)?, Code::new(distance_lengths)?))
}

/// A block of literal bytes and copies of earlier output.
fn packed(
    bits: &mut Bits,
    out: &mut Vec<u8>,
    limit: usize,
    literals: &Code,
    distances: &Code,
) -> Option<()> {
    loop {
        let symbol = literals.read(bits)?;
        if symbol < END_OF_BLOCK {
            out.push(symbol as u8);
        } else if symbol == END_OF_BLOCK {
            return Some(());
        } else {
            let slot = usize::from(symbol) - 257;
            let extra = bits.take(u32::from(*LENGTH_EXTRA.get(slot)?))?;
            let length = usize::from(LENGTH_BASE[slot]) + extra as usize;
            let slot = usize::from(distances.read(bits)?);
            let extra = bits.take(u32::from(*DISTANCE_EXTRA.get(slot)?))?;
            let distance = usize::from(DISTANCE_BASE[slot]) + extra as usize;
            let from = out.len().checked_sub(distance)?;
            // Byte by byte: a copy may run into what it is writing.
            for at in from..from + length {
                out.push(out[at]);
            }
        }
        if out.len() > limit {
            return None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(hex: &str) -> Vec<u8> {
        let digit = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).unwrap();
        (0..hex.len() / 2).map(|index| digit(index * 2)).collect()
    }

    /// Made with zlib at its highest level: a block with codes of its
    /// own, for 900 bytes that follow a simple rule.
    const SENT: &str = "78daedcc811140200000c0d9928812a594885272f65fc00816e8077880081da55cac0fe9ad6acc46a1f5ea627a106a0917cadadde70762dc33a98c73677c6143c8c0b5d9bcbf326a3ac62669b723c6bbc21de57cd6ee0839835297bad4fff50769482ab6";

    fn rule() -> Vec<u8> {
        let byte = |i: usize| ((i * i) % 7 + (i % 13) * 3 + 65) as u8;
        (0..900).map(byte).collect()
    }

    #[test]
    fn a_block_with_the_fixed_codes_unpacks() {
        let packed = bytes("78dacb48cdc9c957c8402701680308b1");
        assert_eq!((packed[2] >> 1) & 3, 1);
        let text = zlib(&packed, 100).unwrap();
        assert_eq!(text, b"hello hello hello hello");
    }

    #[test]
    fn a_block_with_its_own_codes_unpacks() {
        let packed = bytes(SENT);
        assert_eq!((packed[2] >> 1) & 3, 2);
        assert!(zlib(&packed, 1_000).unwrap() == rule());
    }

    #[test]
    fn stored_blocks_unpack() {
        let mut packed = vec![0x78, 0x01];
        packed.extend([0, 3, 0, 0xFC, 0xFF]);
        packed.extend(b"abc");
        packed.extend([1, 2, 0, 0xFD, 0xFF]);
        packed.extend(b"de");
        assert_eq!(zlib(&packed, 5).unwrap(), b"abcde");
        // A length that does not match its own check is refused.
        packed[3] = 4;
        assert!(zlib(&packed, 5).is_none());
    }

    #[test]
    fn more_than_the_limit_is_refused() {
        let packed = bytes(SENT);
        assert!(zlib(&packed, 899).is_none());
        assert!(zlib(&packed, 900).is_some());
    }

    #[test]
    fn data_that_is_not_sound_is_refused() {
        let packed = bytes(SENT);
        for cut in [0, 1, 2, 3, 20, packed.len() - 8] {
            assert!(zlib(&packed[..cut], 1_000).is_none(), "{cut}");
        }
        // Not zlib at all, a preset dictionary, an unknown kind of block.
        assert!(zlib(b"plain text", 100).is_none());
        assert!(zlib(&[0x78, 0xF9, 0, 0, 0, 0], 100).is_none());
        assert!(zlib(&[0x78, 0xDA, 0b111], 100).is_none());
        // A copy from before the start of the output: the fixed codes,
        // then length 3 at distance 1 with nothing written yet.
        assert!(zlib(&[0x78, 0xDA, 0b0000_0011, 0b0000_0010, 0], 100).is_none());
    }

    #[test]
    fn every_byte_flipped_never_panics() {
        let packed = bytes(SENT);
        for at in 0..packed.len() {
            let mut broken = packed.clone();
            broken[at] ^= 0x55;
            let _ = zlib(&broken, 10_000);
        }
    }
}
