//! The first facts of a JPEG file, which a PDF has to state when it
//! holds that file as a picture.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    /// One for grey, three for colour.
    pub components: u8,
}

/// Reads the size and the number of colour components of a JPEG. `None`
/// for what is no JPEG, or one that a PDF cannot hold as it is.
pub fn frame(bytes: &[u8]) -> Option<Frame> {
    if !bytes.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let mut at = 2;
    loop {
        // Segments start with FF, which may be repeated as filling.
        if *bytes.get(at)? != 0xFF {
            return None;
        }
        while *bytes.get(at)? == 0xFF {
            at += 1;
        }
        let marker = bytes[at];
        at += 1;
        match marker {
            // The pixels start, or the file ends, before any size came.
            0xDA | 0xD9 => return None,
            // Markers that stand alone.
            0x01 | 0xD0..=0xD8 => continue,
            _ => {}
        }
        let length = usize::from(u16::from_be_bytes([*bytes.get(at)?, *bytes.get(at + 1)?]));
        let is_frame = matches!(marker, 0xC0..=0xCF) && !matches!(marker, 0xC4 | 0xC8 | 0xCC);
        if !is_frame {
            at += length.max(2);
            continue;
        }
        let head = bytes.get(at + 2..at + 8)?;
        let size = |high: u8, low: u8| u32::from(u16::from_be_bytes([high, low]));
        let (height, width) = (size(head[1], head[2]), size(head[3], head[4]));
        let found = Frame {
            width,
            height,
            components: head[5],
        };
        // Eight bits per sample is all a reader of PDFs has to know.
        let usable = head[0] == 8 && width > 0 && height > 0 && matches!(head[5], 1 | 3);
        return usable.then_some(found);
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// The start of a JPEG file with these facts, without any pixels.
    pub fn header(marker: u8, bits: u8, width: u16, height: u16, components: u8) -> Vec<u8> {
        let mut bytes = vec![0xFF, 0xD8];
        // An application segment and a comment come first, as in life.
        bytes.extend([0xFF, 0xE0, 0, 7, b'J', b'F', b'I', b'F', 0]);
        bytes.extend([0xFF, 0xFF, 0xFE, 0, 4, b'h', b'i']);
        bytes.extend([0xFF, marker, 0, 8 + 3 * components, bits]);
        bytes.extend(height.to_be_bytes());
        bytes.extend(width.to_be_bytes());
        bytes.push(components);
        bytes.extend((0..components).flat_map(|id| [id + 1, 0x11, 0]));
        bytes.extend([0xFF, 0xDA, 0, 2, 0xFF, 0xD9]);
        bytes
    }

    #[test]
    fn size_and_components_are_read() {
        let colour = frame(&header(0xC0, 8, 640, 480, 3)).unwrap();
        assert_eq!(
            (colour.width, colour.height, colour.components),
            (640, 480, 3)
        );
        // A progressive JPEG in grey.
        let grey = frame(&header(0xC2, 8, 1, 65_535, 1)).unwrap();
        assert_eq!((grey.width, grey.height, grey.components), (1, 65_535, 1));
    }

    #[test]
    fn what_a_pdf_cannot_hold_is_refused() {
        // Twelve bits, four components, no size.
        assert_eq!(frame(&header(0xC0, 12, 10, 10, 3)), None);
        assert_eq!(frame(&header(0xC0, 8, 10, 10, 4)), None);
        assert_eq!(frame(&header(0xC0, 8, 0, 10, 3)), None);
        // A table of codes is no frame, whatever its number looks like.
        assert_eq!(frame(&header(0xC4, 8, 10, 10, 3)), None);
    }

    #[test]
    fn what_is_no_jpeg_is_refused_without_a_crash() {
        assert_eq!(frame(b""), None);
        assert_eq!(frame(b"\x89PNG\r\n"), None);
        assert_eq!(frame(&[0xFF, 0xD8, 0x00]), None);
        let whole = header(0xC0, 8, 640, 480, 3);
        // Anything shorter than the segment that states the size.
        for length in 0..28 {
            assert_eq!(frame(&whole[..length]), None, "{length}");
        }
        for at in 0..whole.len() {
            let mut broken = whole.clone();
            broken[at] ^= 0xFF;
            let _ = frame(&broken);
        }
    }
}
