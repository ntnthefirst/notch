//! Icon files taken apart into what a program file stores: every picture
//! as a resource of its own, and per icon a list that names its pictures.

const FILE_HEADER: usize = 6;
const DIRECTORY_ENTRY: usize = 16;
/// The part of a directory entry that the list in a program file copies:
/// size, colours, planes, bits per pixel and the length of the picture.
const DESCRIPTION: usize = 12;
/// The file type that says icon and not cursor.
const ICON: u16 = 1;

/// One picture of an icon file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture<'a> {
    description: [u8; DESCRIPTION],
    pub data: &'a [u8],
}

/// The pictures of an icon file, in the order of the file. `None` when the
/// bytes are not a whole icon file.
pub fn pictures(file: &[u8]) -> Option<Vec<Picture<'_>>> {
    if u16_at(file, 0)? != 0 || u16_at(file, 2)? != ICON {
        return None;
    }
    let count = usize::from(u16_at(file, 4)?);
    let mut pictures = Vec::with_capacity(count);
    for index in 0..count {
        let entry = FILE_HEADER + index * DIRECTORY_ENTRY;
        let description = file.get(entry..entry + DESCRIPTION)?;
        let size = u32_at(file, entry + 8)? as usize;
        let start = u32_at(file, entry + 12)? as usize;
        pictures.push(Picture {
            description: description.try_into().ok()?,
            data: file.get(start..start.checked_add(size)?)?,
        });
    }
    Some(pictures)
}

/// The list that makes one icon out of `pictures`, when they are stored
/// as picture resources numbered from `first_id` on.
pub fn group(pictures: &[Picture<'_>], first_id: u16) -> Vec<u8> {
    let mut out = Vec::with_capacity(FILE_HEADER + pictures.len() * (DESCRIPTION + 2));
    out.extend(0_u16.to_le_bytes());
    out.extend(ICON.to_le_bytes());
    out.extend((pictures.len() as u16).to_le_bytes());
    for (index, picture) in pictures.iter().enumerate() {
        out.extend(picture.description);
        out.extend((first_id + index as u16).to_le_bytes());
    }
    out
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    let field = bytes.get(at..at + 2)?;
    Some(u16::from_le_bytes(field.try_into().ok()?))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    let field = bytes.get(at..at + 4)?;
    Some(u32::from_le_bytes(field.try_into().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An icon file with two pictures: 16 pixels with the bytes `small`,
    /// and 256 pixels with the bytes `large`.
    fn file(small: &[u8], large: &[u8]) -> Vec<u8> {
        let mut out = vec![0, 0, 1, 0, 2, 0];
        let first = FILE_HEADER + 2 * DIRECTORY_ENTRY;
        for (side, data, start) in [(16_u8, small, first), (0, large, first + small.len())] {
            out.extend([side, side, 0, 0, 1, 0, 32, 0]);
            out.extend((data.len() as u32).to_le_bytes());
            out.extend((start as u32).to_le_bytes());
        }
        out.extend(small);
        out.extend(large);
        out
    }

    #[test]
    fn the_pictures_come_out_with_their_size_and_bytes() {
        let file = file(b"small", b"the large one");
        let pictures = pictures(&file).unwrap();
        assert_eq!(pictures.len(), 2);
        // The first byte of a description is the side, with zero for 256.
        assert_eq!(pictures[0].description[0], 16);
        assert_eq!(pictures[0].data, b"small");
        assert_eq!(pictures[1].description[0], 0);
        assert_eq!(pictures[1].data, b"the large one");
    }

    #[test]
    fn the_list_names_each_picture_by_its_number() {
        let file = file(b"small", b"the large one");
        let list = group(&pictures(&file).unwrap(), 7);
        assert_eq!(&list[..6], &[0, 0, 1, 0, 2, 0]);
        assert_eq!(list.len(), 6 + 2 * 14);
        // Size, colours, planes and bits, the length, then the number.
        assert_eq!(&list[6..14], &[16, 16, 0, 0, 1, 0, 32, 0]);
        assert_eq!(&list[14..18], &5_u32.to_le_bytes());
        assert_eq!(&list[18..20], &7_u16.to_le_bytes());
        assert_eq!(&list[20..22], &[0, 0]);
        assert_eq!(&list[28..32], &13_u32.to_le_bytes());
        assert_eq!(&list[32..34], &8_u16.to_le_bytes());
    }

    #[test]
    fn bytes_that_are_not_a_whole_icon_file_are_refused() {
        let good = file(b"small", b"the large one");
        assert_eq!(pictures(&good[..good.len() - 1]), None);
        assert_eq!(pictures(&good[..20]), None);
        assert_eq!(pictures(b""), None);
        let mut cursor = good.clone();
        cursor[2] = 2;
        assert_eq!(pictures(&cursor), None);
    }
}
