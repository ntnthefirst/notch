//! Telling that a document needs a password, before Office is asked.
//!
//! A Word, Excel or PowerPoint file that is protected with a password is
//! no ZIP like its open siblings: it is a compound file, the container
//! of the old formats, that holds the real document encrypted in a
//! stream called `EncryptedPackage`. An old PowerPoint file with a
//! password has a stream `EncryptedSummary`, and PowerPoint takes no
//! password in advance as Word and Excel do. Finding these names takes
//! reading a few sectors, and saves starting Office for a file it would
//! only ask a question about.

use std::io::{self, Read, Seek, SeekFrom};

/// What every compound file starts with.
const MAGIC: [u8; 8] = [0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1];
/// The header, which also says where the first sectors of the tables are.
const HEADER: usize = 512;
/// Where the header keeps the size of a sector, as a power of two.
const SECTOR_SHIFT_AT: usize = 30;
/// Where it keeps the first sector of the directory.
const DIRECTORY_AT: usize = 48;
/// Where its list of the sectors of the allocation table starts, and how
/// many of them it lists.
const TABLE_AT: usize = 76;
const TABLE_SECTORS: usize = 109;
/// A directory entry, and where it keeps the length of its name in bytes.
const ENTRY: usize = 128;
const NAME_LENGTH_AT: usize = 64;
/// From this number on, a sector number is a mark such as "the end".
const MARKS: u32 = 0xffff_fffa;
/// The directory sectors that are looked at before giving up. A file
/// with more streams than fit in these is no encrypted document.
const DIRECTORY_SECTORS: usize = 64;

/// The streams only a file with a password has.
const SEALS: [&str; 2] = ["EncryptedPackage", "EncryptedSummary"];

/// Whether this is a document that only opens with a password. A file
/// that cannot be read through is not.
pub fn is_sealed(file: &mut (impl Read + Seek)) -> bool {
    sealed(file).unwrap_or(false)
}

fn sealed(file: &mut (impl Read + Seek)) -> io::Result<bool> {
    let mut header = [0_u8; HEADER];
    file.seek(SeekFrom::Start(0))?;
    file.read_exact(&mut header)?;
    let shift = u16::from_le_bytes([header[SECTOR_SHIFT_AT], header[SECTOR_SHIFT_AT + 1]]);
    // Sectors are 512 bytes, or 4096 in files of the newer version.
    if header[..MAGIC.len()] != MAGIC || ![9, 12].contains(&shift) {
        return Ok(false);
    }
    let size = 1_usize << shift;
    let per_sector = size / size_of::<u32>();
    let (mut sector, mut table) = (vec![0_u8; size], vec![0_u8; size]);
    let mut number = number_at(&header, DIRECTORY_AT);
    for _ in 0..DIRECTORY_SECTORS {
        if number >= MARKS {
            break;
        }
        read_sector(file, number, &mut sector)?;
        if sector.chunks_exact(ENTRY).any(is_seal) {
            return Ok(true);
        }
        // The allocation table says which sector follows this one.
        let listed = number as usize / per_sector;
        if listed >= TABLE_SECTORS {
            break;
        }
        let table_sector = number_at(&header, TABLE_AT + listed * size_of::<u32>());
        if table_sector >= MARKS {
            break;
        }
        read_sector(file, table_sector, &mut table)?;
        number = number_at(&table, (number as usize % per_sector) * size_of::<u32>());
    }
    Ok(false)
}

fn number_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// Sectors are counted from the end of the header, which takes the room
/// of one sector whatever their size.
fn read_sector(file: &mut (impl Read + Seek), number: u32, sector: &mut [u8]) -> io::Result<()> {
    let start = (u64::from(number) + 1) * sector.len() as u64;
    file.seek(SeekFrom::Start(start))?;
    file.read_exact(sector)
}

/// Whether a directory entry has one of those names. A name is in UTF-16,
/// and its length counts the closing zero.
fn is_seal(entry: &[u8]) -> bool {
    let length = u16::from_le_bytes([entry[NAME_LENGTH_AT], entry[NAME_LENGTH_AT + 1]]);
    SEALS.iter().any(|seal| {
        let name: Vec<u8> = seal.encode_utf16().flat_map(u16::to_le_bytes).collect();
        usize::from(length) == name.len() + size_of::<u16>() && entry.starts_with(&name)
    })
}

#[cfg(test)]
pub mod testing {
    use super::*;

    /// A compound file of 512-byte sectors that holds streams with these
    /// names and nothing in them. The directory is spread over as many
    /// sectors as it needs, placed apart to make the table matter.
    pub fn compound_file(streams: &[&str]) -> Vec<u8> {
        const SECTOR: usize = 512;
        const END: u32 = 0xffff_fffe;
        let names: Vec<&str> = std::iter::once("Root Entry")
            .chain(streams.iter().copied())
            .collect();
        let entries_per_sector = SECTOR / ENTRY;
        let directory_sectors = names.len().div_ceil(entries_per_sector);
        // Sector 0 is the table; the directory takes every second
        // sector after it: 1, 3, 5 and so on.
        let place = |index: usize| 1 + 2 * index;
        let sectors = place(directory_sectors - 1) + 1;
        let mut file = vec![0_u8; SECTOR * (sectors + 1)];
        file[..MAGIC.len()].copy_from_slice(&MAGIC);
        file[SECTOR_SHIFT_AT] = 9;
        file[DIRECTORY_AT..DIRECTORY_AT + 4].copy_from_slice(&1_u32.to_le_bytes());
        file[TABLE_AT..TABLE_AT + 4].copy_from_slice(&0_u32.to_le_bytes());
        for listed in 1..TABLE_SECTORS {
            let at = TABLE_AT + listed * 4;
            file[at..at + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        }
        for index in 0..directory_sectors {
            let next = if index + 1 < directory_sectors {
                place(index + 1) as u32
            } else {
                END
            };
            let at = SECTOR + place(index) * 4;
            file[at..at + 4].copy_from_slice(&next.to_le_bytes());
        }
        for (index, name) in names.iter().enumerate() {
            let sector = place(index / entries_per_sector);
            let at = SECTOR * (sector + 1) + (index % entries_per_sector) * ENTRY;
            let wide: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
            file[at..at + wide.len()].copy_from_slice(&wide);
            let length = (wide.len() + 2) as u16;
            file[at + NAME_LENGTH_AT..at + NAME_LENGTH_AT + 2]
                .copy_from_slice(&length.to_le_bytes());
        }
        file
    }

    /// A document as Office writes it when it has a password.
    pub fn sealed_document() -> Vec<u8> {
        compound_file(&["\u{6}DataSpaces", "EncryptionInfo", SEALS[0]])
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::testing::{compound_file, sealed_document};
    use super::*;

    fn check(bytes: Vec<u8>) -> bool {
        is_sealed(&mut Cursor::new(bytes))
    }

    #[test]
    fn a_document_with_a_password_is_told() {
        assert!(check(sealed_document()));
        // Also when its entry sits in a later sector of the directory.
        let far = ["a", "b", "c", "d", "e", "f", "g", "h", "i", SEALS[0]];
        assert!(check(compound_file(&far)));
        // And an old presentation.
        let old = ["PowerPoint Document", "Current User", SEALS[1]];
        assert!(check(compound_file(&old)));
    }

    #[test]
    fn an_old_document_without_one_is_not() {
        assert!(!check(compound_file(&[
            "WordDocument",
            "1Table",
            "\u{5}SummaryInformation"
        ])));
        // A name that only starts or ends the same is another stream.
        assert!(!check(compound_file(&[
            "EncryptedPackage2",
            "EncryptedPackag"
        ])));
    }

    #[test]
    fn other_files_and_damaged_ones_are_not() {
        assert!(!check(b"PK\x03\x04 an open document is a zip".to_vec()));
        assert!(!check(Vec::new()));
        assert!(!check(MAGIC.to_vec()));
        // The directory is said to start beyond the end of the file.
        let mut cut = sealed_document();
        cut.truncate(HEADER + 100);
        assert!(!check(cut));
        // A directory that points at itself for ever is given up on.
        let mut circle = compound_file(&["a"]);
        circle[HEADER + 4..HEADER + 8].copy_from_slice(&1_u32.to_le_bytes());
        assert!(!check(circle));
        let mut odd = sealed_document();
        odd[SECTOR_SHIFT_AT] = 3;
        assert!(!check(odd));
    }
}
