//! Reed-Solomon error correction over GF(256), the field QR codes use.

/// The low byte of the field polynomial x^8 + x^4 + x^3 + x^2 + 1.
const REDUCTION: u8 = 0x1D;

/// Multiplies two field elements. Shift-and-add needs no tables, and a
/// symbol is small enough that the speed does not matter.
pub fn mul(a: u8, b: u8) -> u8 {
    let mut product = 0_u8;
    for bit in (0..8).rev() {
        product = (product << 1) ^ ((product >> 7) * REDUCTION);
        product ^= ((b >> bit) & 1) * a;
    }
    product
}

/// The generator polynomial with the given number of roots, highest power
/// first and without its leading coefficient, which is always one.
pub fn generator(degree: usize) -> Vec<u8> {
    let mut poly = vec![0_u8; degree];
    if let Some(last) = poly.last_mut() {
        *last = 1;
    }
    // Multiply by (x - 2^0), (x - 2^1), ... one root at a time.
    let mut root = 1_u8;
    for _ in 0..degree {
        for index in 0..degree {
            poly[index] = mul(poly[index], root);
            if let Some(next) = poly.get(index + 1).copied() {
                poly[index] ^= next;
            }
        }
        root = mul(root, 2);
    }
    poly
}

/// The error correction codewords for one block: the remainder of the data
/// polynomial divided by the generator.
pub fn remainder(data: &[u8], generator: &[u8]) -> Vec<u8> {
    let mut rest = vec![0_u8; generator.len()];
    if rest.is_empty() {
        return rest;
    }
    for byte in data {
        let factor = byte ^ rest[0];
        rest.rotate_left(1);
        if let Some(last) = rest.last_mut() {
            *last = 0;
        }
        for (slot, coefficient) in rest.iter_mut().zip(generator) {
            *slot ^= mul(*coefficient, factor);
        }
    }
    rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multiplication_follows_the_field_rules() {
        assert_eq!(mul(0, 0x53), 0);
        assert_eq!(mul(1, 0x53), 0x53);
        // 2^8 wraps around through the field polynomial.
        assert_eq!(mul(0x80, 2), 0x1D);
        for a in [3_u8, 0x57, 0xCA, 0xFF] {
            for b in [2_u8, 0x13, 0x83, 0xFE] {
                assert_eq!(mul(a, b), mul(b, a));
                assert_eq!(mul(a, b ^ 0x35), mul(a, b) ^ mul(a, 0x35));
            }
        }
    }

    #[test]
    fn the_shortest_generator_matches_the_specification() {
        // Annex A lists the generator for seven error correction codewords
        // as powers of two: 87, 229, 146, 149, 238, 102, 21.
        let powers = [87, 229, 146, 149, 238, 102, 21];
        let expected: Vec<u8> = powers.iter().map(|power| power_of_two(*power)).collect();
        assert_eq!(generator(7), expected);
    }

    fn power_of_two(exponent: u32) -> u8 {
        (0..exponent).fold(1, |value, _| mul(value, 2))
    }

    #[test]
    fn the_specification_example_gets_its_error_correction() {
        // ISO/IEC 18004 Annex I: "01234567" as a version 1-M symbol.
        let data = [
            0x10, 0x20, 0x0C, 0x56, 0x61, 0x80, 0xEC, 0x11, 0xEC, 0x11, 0xEC, 0x11, 0xEC, 0x11,
            0xEC, 0x11,
        ];
        let expected = [0xA5, 0x24, 0xD4, 0xC1, 0xED, 0x36, 0xC7, 0x87, 0x2C, 0x55];
        assert_eq!(remainder(&data, &generator(10)), expected);
    }

    #[test]
    fn a_widely_published_example_gets_its_error_correction() {
        // "HELLO WORLD" as a version 1-M symbol.
        let data = [
            32, 91, 11, 120, 209, 114, 220, 77, 67, 64, 236, 17, 236, 17, 236, 17,
        ];
        let expected = [196, 35, 39, 119, 235, 215, 231, 226, 93, 23];
        assert_eq!(remainder(&data, &generator(10)), expected);
    }
}
