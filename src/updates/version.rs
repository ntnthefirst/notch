//! The number of a version: three numbers, with no word behind them.

use std::fmt;

/// The version of this program.
pub const OWN: Version = match Version::parse(env!("CARGO_PKG_VERSION")) {
    Some(version) => version,
    None => panic!("the version in Cargo.toml is not three numbers"),
};

/// Longest number in a version, in digits. It fits in the number.
const DIGITS_MAX: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    major: u32,
    minor: u32,
    patch: u32,
}

impl Version {
    /// Reads `1.2.3` and nothing that only looks like it: no fourth number,
    /// no zero in front, and nothing behind it such as `-beta`.
    pub const fn parse(text: &str) -> Option<Self> {
        let bytes = text.as_bytes();
        let mut numbers = [0_u32; 3];
        let mut which = 0;
        let mut digits = 0;
        let mut at = 0;
        while at < bytes.len() {
            let byte = bytes[at];
            if byte == b'.' {
                if digits == 0 || which == 2 {
                    return None;
                }
                which += 1;
                digits = 0;
            } else if byte.is_ascii_digit() {
                let after_zero = digits > 0 && numbers[which] == 0;
                if after_zero || digits == DIGITS_MAX {
                    return None;
                }
                numbers[which] = numbers[which] * 10 + (byte - b'0') as u32;
                digits += 1;
            } else {
                return None;
            }
            at += 1;
        }
        if which != 2 || digits == 0 {
            return None;
        }
        let [major, minor, patch] = numbers;
        Some(Self {
            major,
            minor,
            patch,
        })
    }

    /// Reads the tag of a release: `v1.2.3`.
    pub fn from_tag(tag: &str) -> Option<Self> {
        Self::parse(tag.strip_prefix('v')?)
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    #[test]
    fn three_numbers_make_a_version() {
        assert_eq!(of("1.20.300").to_string(), "1.20.300");
        assert_eq!(of("0.0.0").to_string(), "0.0.0");
        assert_eq!(of("999999.0.1").to_string(), "999999.0.1");
        assert_eq!(Version::from_tag("v1.2.3"), Some(of("1.2.3")));
        assert_eq!(OWN.to_string(), env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn anything_else_is_no_version() {
        for text in [
            "",
            "1",
            "1.2",
            "1.2.",
            ".1.2",
            "1..2",
            "1.2.3.4",
            "1.2.3.",
            "01.2.3",
            "1.02.3",
            "1.2.00",
            "v1.2.3",
            " 1.2.3",
            "1.2.3 ",
            "1.2.3-beta",
            "1.2.3+4",
            "+1.2.3",
            "1.-2.3",
            "1.2.x",
            "1,2,3",
            "1234567.0.0",
            "\u{661}.2.3",
        ] {
            assert_eq!(Version::parse(text), None, "{text}");
        }
        for tag in [
            "1.2.3",
            "V1.2.3",
            "vv1.2.3",
            "v1.2.3-rc.1",
            "v",
            "version1.2.3",
        ] {
            assert_eq!(Version::from_tag(tag), None, "{tag}");
        }
    }

    #[test]
    fn versions_are_compared_by_number_and_not_by_letter() {
        let rising = [
            "0.9.9", "1.0.0", "1.0.9", "1.0.10", "1.2.0", "1.10.0", "2.0.0",
        ];
        for pair in rising.windows(2) {
            assert!(of(pair[0]) < of(pair[1]), "{pair:?}");
        }
        assert!(of("1.0.0") <= of("1.0.0"));
    }
}
