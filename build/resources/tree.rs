//! The resource section of a program file: a table of contents in three
//! levels (kind, number, language) followed by the data itself.

use std::collections::BTreeMap;

/// One thing stored in the program file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resource {
    /// What it is, as one of the numbers Windows defines.
    pub kind: u16,
    /// Which one of that kind.
    pub id: u16,
    pub data: Vec<u8>,
}

/// The contents of the resource section.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    pub bytes: Vec<u8>,
    /// Where in `bytes` the fields are that hold the place of a piece of
    /// data. Each holds an offset in the section, and the linker has to
    /// turn it into an address in the program.
    pub addresses: Vec<u32>,
}

/// The language every resource is stored under: English (United States).
/// The app chooses its own language at run time, so one entry is enough.
pub const LANGUAGE: u16 = 0x0409;

const TABLE: usize = 16;
const ENTRY: usize = 8;
const DATA_ENTRY: usize = 16;
/// Marks an entry that leads to another table and not to data.
const TO_TABLE: u32 = 0x8000_0000;
const ALIGNMENT: usize = 8;

/// Lays out `resources` as a resource section. Kinds and numbers end up in
/// rising order, as Windows requires for its search. Of two resources with
/// the same kind and number, the later one is kept.
pub fn section(resources: &[Resource]) -> Section {
    let mut kinds: Kinds<'_> = BTreeMap::new();
    for resource in resources {
        let numbers = kinds.entry(resource.kind).or_default();
        numbers.insert(resource.id, &resource.data);
    }
    let data: Vec<&[u8]> = kinds.values().flat_map(BTreeMap::values).copied().collect();

    let mut out = Vec::new();
    let descriptions = tables(&mut out, &kinds);
    let mut addresses = Vec::new();
    let mut place = descriptions + data.len() * DATA_ENTRY;
    for bytes in &data {
        place = place.next_multiple_of(ALIGNMENT);
        addresses.push(out.len() as u32);
        // Place and size, then the code page and a reserved field, which
        // both stay zero.
        put_u32(&mut out, place as u32);
        put_u32(&mut out, bytes.len() as u32);
        out.extend([0; 8]);
        place += bytes.len();
    }
    for bytes in &data {
        out.resize(out.len().next_multiple_of(ALIGNMENT), 0);
        out.extend(*bytes);
    }
    out.resize(out.len().next_multiple_of(ALIGNMENT), 0);
    Section {
        bytes: out,
        addresses,
    }
}

/// The data of every resource, by kind and then by number.
type Kinds<'a> = BTreeMap<u16, BTreeMap<u16, &'a [u8]>>;

/// Writes the three levels of tables: the table of kinds, a table of
/// numbers per kind, and a table of languages per resource. Returns where
/// the descriptions of the resources start, which is right after them.
fn tables(out: &mut Vec<u8>, kinds: &Kinds<'_>) -> usize {
    let count: usize = kinds.values().map(BTreeMap::len).sum();
    let number_tables = TABLE + ENTRY * kinds.len();
    let number_tables_size: usize = kinds.values().map(|ids| TABLE + ENTRY * ids.len()).sum();
    let language_tables = number_tables + number_tables_size;
    let descriptions = language_tables + count * (TABLE + ENTRY);

    table(out, kinds.len());
    let mut next = number_tables;
    for (kind, ids) in kinds {
        entry(out, *kind, next as u32 | TO_TABLE);
        next += TABLE + ENTRY * ids.len();
    }
    let mut next = language_tables;
    for ids in kinds.values() {
        table(out, ids.len());
        for id in ids.keys() {
            entry(out, *id, next as u32 | TO_TABLE);
            next += TABLE + ENTRY;
        }
    }
    for index in 0..count {
        table(out, 1);
        entry(out, LANGUAGE, (descriptions + index * DATA_ENTRY) as u32);
    }
    descriptions
}

/// The head of a table with `entries` numbered entries. The fields before
/// the counts (flags, time, version, named entries) all stay zero.
fn table(out: &mut Vec<u8>, entries: usize) {
    out.extend([0; 14]);
    out.extend((entries as u16).to_le_bytes());
}

fn entry(out: &mut Vec<u8>, number: u16, target: u32) {
    put_u32(out, u32::from(number));
    put_u32(out, target);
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

    fn resource(kind: u16, id: u16, data: &[u8]) -> Resource {
        Resource {
            kind,
            id,
            data: data.to_vec(),
        }
    }

    /// The numbers and targets of the entries of the table at `at`.
    fn entries(bytes: &[u8], at: usize) -> Vec<(u32, u32)> {
        let count = usize::from(u16_at(bytes, at + 14));
        (0..count)
            .map(|index| at + TABLE + index * ENTRY)
            .map(|entry| (u32_at(bytes, entry), u32_at(bytes, entry + 4)))
            .collect()
    }

    /// Follows the three levels the way Windows does.
    fn find(section: &Section, kind: u16, id: u16) -> Option<Vec<u8>> {
        let bytes = &section.bytes;
        let step = |table: usize, number: u16| {
            entries(bytes, table)
                .into_iter()
                .find(|(found, _)| *found == u32::from(number))
                .map(|(_, target)| target)
        };
        let numbers = step(0, kind)?;
        assert_ne!(numbers & TO_TABLE, 0);
        let languages = step((numbers & !TO_TABLE) as usize, id)?;
        assert_ne!(languages & TO_TABLE, 0);
        let description = step((languages & !TO_TABLE) as usize, LANGUAGE)? as usize;
        assert!(section.addresses.contains(&(description as u32)));
        let place = u32_at(bytes, description) as usize;
        let size = u32_at(bytes, description + 4) as usize;
        Some(bytes[place..place + size].to_vec())
    }

    #[test]
    fn every_resource_is_found_again_through_the_tables() {
        let section = section(&[
            resource(24, 1, b"manifest"),
            resource(3, 2, b"second icon"),
            resource(3, 1, b"first"),
            resource(14, 1, &[]),
        ]);
        assert_eq!(find(&section, 3, 1).unwrap(), b"first");
        assert_eq!(find(&section, 3, 2).unwrap(), b"second icon");
        assert_eq!(find(&section, 14, 1).unwrap(), b"");
        assert_eq!(find(&section, 24, 1).unwrap(), b"manifest");
        assert_eq!(find(&section, 24, 2), None);
        assert_eq!(find(&section, 16, 1), None);
    }

    #[test]
    fn kinds_and_numbers_are_listed_in_rising_order() {
        let section = section(&[
            resource(24, 1, b"c"),
            resource(3, 7, b"b"),
            resource(3, 2, b"a"),
        ]);
        let kinds = entries(&section.bytes, 0);
        assert_eq!(
            kinds.iter().map(|(kind, _)| *kind).collect::<Vec<_>>(),
            [3, 24]
        );
        let icons = entries(&section.bytes, (kinds[0].1 & !TO_TABLE) as usize);
        assert_eq!(icons.iter().map(|(id, _)| *id).collect::<Vec<_>>(), [2, 7]);
    }

    #[test]
    fn there_is_one_address_to_fix_per_resource_and_data_is_aligned() {
        let section = section(&[
            resource(3, 1, b"abc"),
            resource(3, 2, b"defgh"),
            resource(16, 1, b"i"),
        ]);
        assert_eq!(section.addresses.len(), 3);
        assert_eq!(section.bytes.len() % ALIGNMENT, 0);
        for address in &section.addresses {
            let place = u32_at(&section.bytes, *address as usize);
            assert_eq!(place as usize % ALIGNMENT, 0);
        }
    }

    #[test]
    fn a_later_resource_replaces_an_earlier_one_with_the_same_name() {
        let section = section(&[resource(3, 1, b"old"), resource(3, 1, b"new")]);
        assert_eq!(section.addresses.len(), 1);
        assert_eq!(find(&section, 3, 1).unwrap(), b"new");
    }
}
