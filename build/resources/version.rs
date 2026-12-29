//! The version details of the program file: what Explorer shows under
//! Properties, Details, and what Task Manager names the process by.
//!
//! The format is a tree. Every node has a length, a name in UTF-16, a
//! value and child nodes, and everything starts on a multiple of four.

/// The language and character set the texts are filed under: English
/// (United States) in Unicode. The name of the table is the same two
/// numbers in hexadecimal.
const LANGUAGE: u16 = 0x0409;
const UNICODE: u16 = 1200;
const TABLE: &str = "040904B0";

/// Marks the fixed part, so that readers can check they found it.
const SIGNATURE: u32 = 0xFEEF_04BD;
const STRUCTURE_VERSION: u32 = 0x0001_0000;
/// Which of the flags below it are meaningful: all six defined ones.
const FLAGS_MASK: u32 = 0x3F;
/// Made for 32-bit Windows on NT, which is what 64-bit programs state too.
const OS_NT_WINDOWS32: u32 = 0x0004_0004;
const TYPE_APPLICATION: u32 = 1;

/// The four numbers of a version, from text such as `1.2.3`. A part after
/// `-` or `+` is left out, and missing numbers are zero. `None` when a
/// number is not a number or there are more than four.
pub fn numbers(version: &str) -> Option<[u16; 4]> {
    let plain = version.split(['-', '+']).next()?;
    let mut numbers = [0_u16; 4];
    let mut parts = plain.split('.');
    for number in &mut numbers {
        match parts.next() {
            Some(part) => *number = part.parse().ok()?,
            None => break,
        }
    }
    parts.next().is_none().then_some(numbers)
}

/// The version resource with `version` as file and product version and
/// `texts` as its named texts.
pub fn resource(version: [u16; 4], texts: &[(&str, &str)]) -> Vec<u8> {
    let strings: Vec<Vec<u8>> = texts
        .iter()
        .map(|(name, text)| {
            let value = utf16(text);
            // The length of a text is counted in characters.
            node(name, &value, (value.len() / 2) as u16, true, &[])
        })
        .collect();
    let table = node(TABLE, &[], 0, true, &strings);
    let string_info = node("StringFileInfo", &[], 0, true, &[table]);
    let translation = [LANGUAGE.to_le_bytes(), UNICODE.to_le_bytes()].concat();
    let languages = node("Translation", &translation, 4, false, &[]);
    let var_info = node("VarFileInfo", &[], 0, true, &[languages]);
    let fixed = fixed(version);
    node(
        "VS_VERSION_INFO",
        &fixed,
        fixed.len() as u16,
        false,
        &[string_info, var_info],
    )
}

/// The part with the numbers, which is the same in every program file.
fn fixed(version: [u16; 4]) -> Vec<u8> {
    let [major, minor, patch, build] = version.map(u32::from);
    let high = major << 16 | minor;
    let low = patch << 16 | build;
    let fields = [
        SIGNATURE,
        STRUCTURE_VERSION,
        // The file version and then the product version.
        high,
        low,
        high,
        low,
        FLAGS_MASK,
        // No flags: not a debug build, not a prerelease, not patched.
        0,
        OS_NT_WINDOWS32,
        TYPE_APPLICATION,
        // No subtype and no date.
        0,
        0,
        0,
    ];
    fields
        .iter()
        .flat_map(|field| field.to_le_bytes())
        .collect()
}

/// One node of the tree. `value_length` is what the format wants stated
/// for the value, which is not always its length in bytes.
fn node(name: &str, value: &[u8], value_length: u16, text: bool, children: &[Vec<u8>]) -> Vec<u8> {
    // The length comes first and is filled in at the end.
    let mut out = vec![0, 0];
    out.extend(value_length.to_le_bytes());
    out.extend(u16::from(text).to_le_bytes());
    out.extend(utf16(name));
    align(&mut out);
    out.extend(value);
    for child in children {
        align(&mut out);
        out.extend(child);
    }
    let length = (out.len() as u16).to_le_bytes();
    out.splice(..2, length);
    out
}

fn align(out: &mut Vec<u8>) {
    out.resize(out.len().next_multiple_of(4), 0);
}

/// Text as the format stores it: UTF-16 with a zero at the end.
fn utf16(text: &str) -> Vec<u8> {
    text.encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u16_at(bytes: &[u8], at: usize) -> u16 {
        u16::from_le_bytes(bytes[at..at + 2].try_into().unwrap())
    }

    fn u32_at(bytes: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
    }

    fn position(bytes: &[u8], text: &str) -> usize {
        let wanted = utf16(text);
        bytes
            .windows(wanted.len())
            .position(|window| window == wanted)
            .unwrap()
    }

    #[test]
    fn versions_are_read_from_the_text_cargo_gives() {
        assert_eq!(numbers("0.1.0"), Some([0, 1, 0, 0]));
        assert_eq!(numbers("12.3.456-beta.2+build"), Some([12, 3, 456, 0]));
        assert_eq!(numbers("1.2.3.4"), Some([1, 2, 3, 4]));
        assert_eq!(numbers("1.2.3.4.5"), None);
        assert_eq!(numbers("1.x.3"), None);
        assert_eq!(numbers("1.70000.0"), None);
    }

    #[test]
    fn the_resource_starts_with_its_length_and_the_fixed_part() {
        let resource = resource([1, 2, 3, 4], &[("ProductName", "Notch")]);
        assert_eq!(usize::from(u16_at(&resource, 0)), resource.len());
        assert_eq!(u16_at(&resource, 2), 52);
        assert_eq!(u16_at(&resource, 4), 0);
        assert_eq!(position(&resource, "VS_VERSION_INFO"), 6);
        // The name with its zero ends at 38, so the value starts at 40.
        assert_eq!(u32_at(&resource, 40), 0xFEEF_04BD);
        assert_eq!(u32_at(&resource, 48), 0x0001_0002);
        assert_eq!(u32_at(&resource, 52), 0x0003_0004);
        assert_eq!(u32_at(&resource, 56), 0x0001_0002);
        assert_eq!(u32_at(&resource, 60), 0x0003_0004);
    }

    #[test]
    fn a_text_states_its_length_in_characters_and_follows_its_name() {
        let resource = resource([0, 1, 0, 0], &[("ProductName", "Notch")]);
        let name = position(&resource, "ProductName");
        // Six characters with the zero, and the node holds text.
        assert_eq!(u16_at(&resource, name - 4), 6);
        assert_eq!(u16_at(&resource, name - 2), 1);
        let value = (name + utf16("ProductName").len()).next_multiple_of(4);
        assert_eq!(&resource[value..value + 12], &utf16("Notch")[..]);
        // The node is as long as its head, its name and its value.
        assert_eq!(
            usize::from(u16_at(&resource, name - 6)),
            value + 12 - (name - 6)
        );
    }

    #[test]
    fn the_texts_are_filed_under_english_in_unicode() {
        let resource = resource([0, 1, 0, 0], &[("ProductName", "Notch")]);
        assert!(position(&resource, "StringFileInfo") < position(&resource, "040904B0"));
        let translation = position(&resource, "Translation");
        let value = (translation + utf16("Translation").len()).next_multiple_of(4);
        assert_eq!(&resource[value..value + 4], &[0x09, 0x04, 0xB0, 0x04]);
        assert_eq!(resource.len(), value + 4);
    }

    #[test]
    fn every_node_starts_on_a_multiple_of_four() {
        let texts = [("A", "odd"), ("Name", "even"), ("Comments", "longer text")];
        let resource = resource([0, 1, 0, 0], &texts);
        for (name, _) in texts {
            // A node starts six bytes before its name.
            assert_eq!((position(&resource, name) - 6) % 4, 0, "{name}");
        }
    }
}
