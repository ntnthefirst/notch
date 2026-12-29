//! An object file that holds nothing but the resource section, in the
//! format the linker reads (COFF, for 64-bit x86).

use super::tree::Section;

const MACHINE_X64: u16 = 0x8664;
const FILE_HEADER: u32 = 20;
const SECTION_HEADER: u32 = 40;
const RELOCATION: u32 = 10;
const SYMBOL: u32 = 18;
/// The name that makes the linker treat the section as resources.
const NAME: [u8; 8] = *b".rsrc\0\0\0";
/// Initialised data, aligned to four bytes, that the program may read.
const CHARACTERISTICS: u32 = 0x0000_0040 | 0x0030_0000 | 0x4000_0000;
/// The kind of fix that turns an offset in the section into an address
/// relative to where the program is loaded, which is what the resource
/// tables hold.
const ADDRESS_FROM_IMAGE_BASE: u16 = 3;
/// A symbol that only this file knows.
const STATIC: u8 = 3;

/// The object file for `section`. `None` when the section is too large for
/// the format, which no set of icons comes near.
pub fn object(section: &Section) -> Option<Vec<u8>> {
    let size = u32::try_from(section.bytes.len()).ok()?;
    let fixes = u16::try_from(section.addresses.len()).ok()?;
    let data_at = FILE_HEADER + SECTION_HEADER;
    let fixes_at = data_at.checked_add(size)?;
    let symbols_at = fixes_at.checked_add(u32::from(fixes) * RELOCATION)?;

    let mut out = Vec::with_capacity((symbols_at + SYMBOL + 4) as usize);
    // The file header: one section, no time stamp, one symbol, and no
    // optional header or flags.
    put_u16(&mut out, MACHINE_X64);
    put_u16(&mut out, 1);
    put_u32(&mut out, 0);
    put_u32(&mut out, symbols_at);
    put_u32(&mut out, 1);
    put_u16(&mut out, 0);
    put_u16(&mut out, 0);
    // The section header. Size and address in memory are for the linker
    // to decide, and there are no line numbers.
    out.extend(NAME);
    put_u32(&mut out, 0);
    put_u32(&mut out, 0);
    put_u32(&mut out, size);
    put_u32(&mut out, data_at);
    put_u32(&mut out, fixes_at);
    put_u32(&mut out, 0);
    put_u16(&mut out, fixes);
    put_u16(&mut out, 0);
    put_u32(&mut out, CHARACTERISTICS);

    out.extend(&section.bytes);
    for address in &section.addresses {
        // Where to fix, against which symbol (the only one), and how.
        put_u32(&mut out, *address);
        put_u32(&mut out, 0);
        put_u16(&mut out, ADDRESS_FROM_IMAGE_BASE);
    }
    // The one symbol: the start of section 1. No type, no extra records.
    out.extend(NAME);
    put_u32(&mut out, 0);
    put_u16(&mut out, 1);
    put_u16(&mut out, 0);
    out.extend([STATIC, 0]);
    // The table of long names is empty, and still states its own size.
    put_u32(&mut out, 4);
    Some(out)
}

fn put_u16(out: &mut Vec<u8>, value: u16) {
    out.extend(value.to_le_bytes());
}

fn put_u32(out: &mut Vec<u8>, value: u32) {
    out.extend(value.to_le_bytes());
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

    fn sample() -> Section {
        Section {
            bytes: (0..24).collect(),
            addresses: vec![4, 16],
        }
    }

    #[test]
    fn the_headers_describe_one_resource_section_for_x64() {
        let file = object(&sample()).unwrap();
        assert_eq!(u16_at(&file, 0), 0x8664);
        assert_eq!(u16_at(&file, 2), 1);
        assert_eq!(&file[20..28], b".rsrc\0\0\0");
        assert_eq!(u32_at(&file, 36), 24);
        assert_eq!(u32_at(&file, 40), 60);
        assert_eq!(u32_at(&file, 44), 84);
        assert_eq!(u16_at(&file, 52), 2);
        assert_eq!(&file[60..84], &sample().bytes[..]);
    }

    #[test]
    fn every_address_gets_a_fix_relative_to_the_image_base() {
        let file = object(&sample()).unwrap();
        for (index, address) in [4_u32, 16].into_iter().enumerate() {
            let at = 84 + index * 10;
            assert_eq!(u32_at(&file, at), address);
            assert_eq!(u32_at(&file, at + 4), 0);
            assert_eq!(u16_at(&file, at + 8), 3);
        }
    }

    #[test]
    fn the_symbol_table_follows_the_fixes_and_names_the_section() {
        let file = object(&sample()).unwrap();
        let symbols = u32_at(&file, 8) as usize;
        assert_eq!(symbols, 84 + 2 * 10);
        assert_eq!(u32_at(&file, 12), 1);
        assert_eq!(&file[symbols..symbols + 8], b".rsrc\0\0\0");
        assert_eq!(u16_at(&file, symbols + 12), 1);
        assert_eq!(file[symbols + 16], 3);
        assert_eq!(u32_at(&file, symbols + 18), 4);
        assert_eq!(file.len(), symbols + 22);
    }

    #[test]
    fn more_fixes_than_the_format_can_count_are_refused() {
        let section = Section {
            bytes: vec![0; 8],
            addresses: vec![0; 70_000],
        };
        assert_eq!(object(&section), None);
    }
}
