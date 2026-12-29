//! Writing a PDF: the objects one after the other, then the table that
//! says where each of them is.

use std::fmt::Write as _;
use std::io::{self, ErrorKind, Write};

use super::object::{Dict, Object};

/// The second line holds bytes above 127, which tells programs that
/// pass files on that this is no text.
const HEADER: &[u8] = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n";
/// The table has room for ten digits.
const LAST_PLACE: u64 = 9_999_999_999;

pub struct Writer<W: Write> {
    out: W,
    at: u64,
    /// Where each object was written. The first one has number 1.
    places: Vec<Option<u64>>,
}

impl<W: Write> Writer<W> {
    pub fn new(mut out: W) -> io::Result<Self> {
        out.write_all(HEADER)?;
        let (at, places) = (HEADER.len() as u64, Vec::new());
        Ok(Self { out, at, places })
    }

    /// Claims the next object number, to be written later.
    pub fn reserve(&mut self) -> u32 {
        self.places.push(None);
        self.places.len() as u32
    }

    /// Writes an object that is no stream under a reserved number.
    pub fn object(&mut self, number: u32, object: &Object) -> io::Result<()> {
        let mut text = format!("{number} 0 obj\n").into_bytes();
        write(object, &mut text);
        text.extend(b"\nendobj\n");
        self.note_place(number)?;
        self.put(&text)
    }

    /// Writes a table and its bytes under a reserved number.
    pub fn stream(&mut self, number: u32, dict: &Dict, data: &[u8]) -> io::Result<()> {
        let mut dict = dict.clone();
        let length = i64::try_from(data.len()).map_err(|_| ErrorKind::InvalidInput)?;
        dict.set(b"Length", Object::Integer(length));
        let mut text = format!("{number} 0 obj\n").into_bytes();
        write(&Object::Dict(dict), &mut text);
        text.extend(b"\nstream\n");
        self.note_place(number)?;
        self.put(&text)?;
        self.put(data)?;
        self.put(b"\nendstream\nendobj\n")
    }

    /// Ends a file whose pages are the objects `kids`, in that order.
    /// `catalog` and `group` are reserved numbers for the two objects
    /// that tie the pages together.
    pub fn finish(mut self, catalog: u32, group: u32, kids: &[u32]) -> io::Result<()> {
        let mut pages = Dict::default();
        let count = i64::try_from(kids.len()).map_err(|_| ErrorKind::InvalidInput)?;
        pages.set(b"Type", Object::name("Pages"));
        pages.set(
            b"Kids",
            Object::Array(kids.iter().map(|&kid| Object::Reference(kid)).collect()),
        );
        pages.set(b"Count", Object::Integer(count));
        self.object(group, &Object::Dict(pages))?;
        let mut root = Dict::default();
        root.set(b"Type", Object::name("Catalog"));
        root.set(b"Pages", Object::Reference(group));
        self.object(catalog, &Object::Dict(root))?;

        let table = self.at;
        let size = self.places.len() + 1;
        let mut text = format!("xref\n0 {size}\n0000000000 65535 f \n");
        for place in &self.places {
            // Every line is twenty bytes, which is how they are found.
            let _ = match place {
                Some(place) => writeln!(text, "{place:010} 00000 n "),
                None => writeln!(text, "0000000000 65535 f "),
            };
        }
        let _ = write!(
            text,
            "trailer\n<< /Size {size} /Root {catalog} 0 R >>\nstartxref\n{table}\n%%EOF\n"
        );
        self.put(text.as_bytes())?;
        self.out.flush()
    }

    fn note_place(&mut self, number: u32) -> io::Result<()> {
        let index = (number as usize).checked_sub(1);
        match index.and_then(|index| self.places.get_mut(index)) {
            Some(place @ None) if self.at <= LAST_PLACE => {
                *place = Some(self.at);
                Ok(())
            }
            // Not reserved, written twice, or a file beyond ten digits.
            _ => Err(ErrorKind::InvalidInput.into()),
        }
    }

    fn put(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.out.write_all(bytes)?;
        self.at += bytes.len() as u64;
        Ok(())
    }
}

/// An object as the format writes it.
pub fn write(object: &Object, out: &mut Vec<u8>) {
    match object {
        // Bytes cannot be written inside another object.
        Object::Null | Object::Stream(..) => out.extend(b"null"),
        Object::Bool(true) => out.extend(b"true"),
        Object::Bool(false) => out.extend(b"false"),
        Object::Integer(value) => out.extend(value.to_string().bytes()),
        Object::Real(text) => out.extend(text.bytes()),
        Object::Name(name) => write_name(name, out),
        Object::String(text) => write_string(text, out),
        Object::Array(items) => {
            out.push(b'[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(b' ');
                }
                write(item, out);
            }
            out.push(b']');
        }
        Object::Dict(dict) => {
            out.extend(b"<<");
            for (key, value) in dict.entries() {
                write_name(key, out);
                out.push(b' ');
                write(value, out);
            }
            out.extend(b">>");
        }
        Object::Reference(number) => out.extend(format!("{number} 0 R").bytes()),
    }
}

fn write_name(name: &[u8], out: &mut Vec<u8>) {
    out.push(b'/');
    for &byte in name {
        let plain = byte.is_ascii_graphic() && !b"()<>[]{}/%#".contains(&byte);
        if plain {
            out.push(byte);
        } else {
            out.extend(format!("#{byte:02X}").bytes());
        }
    }
}

fn write_string(text: &[u8], out: &mut Vec<u8>) {
    let readable = text
        .iter()
        .all(|byte| byte.is_ascii_graphic() || *byte == b' ');
    if !readable {
        out.push(b'<');
        for byte in text {
            out.extend(format!("{byte:02X}").bytes());
        }
        out.push(b'>');
        return;
    }
    out.push(b'(');
    for &byte in text {
        if matches!(byte, b'(' | b')' | b'\\') {
            out.push(b'\\');
        }
        out.push(byte);
    }
    out.push(b')');
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::convert::pdf::lexer::Lexer;
    use crate::convert::pdf::parser;

    fn parse(text: &[u8]) -> Object {
        parser::object(&mut Lexer::new(text, 0)).unwrap()
    }

    #[test]
    fn what_is_written_reads_back_the_same() {
        let texts: [&[u8]; 6] = [
            b"<< /A 1 /B [2 0 R -3 4.50 -.5 (x)] /C << /D true /E null /F false >> /G /H >>",
            b"[/With#20space /Hash#23 /Br#28ack#29ets /#C3#A9]",
            b"[(plain) (bra(ck)ets) (back\\\\slash \\) \\() <00FF10> (line\\nfeed) ()]",
            b"[[[]] << >> [<< /K [] >>]]",
            b"99999999999999999999",
            b"12",
        ];
        for text in texts {
            let object = parse(text);
            let mut written = Vec::new();
            write(&object, &mut written);
            assert_eq!(
                parse(&written),
                object,
                "{}",
                String::from_utf8_lossy(&written)
            );
        }
    }

    #[test]
    fn a_file_is_laid_out_as_the_format_says() {
        let mut file = Vec::new();
        let mut writer = Writer::new(&mut file).unwrap();
        let (catalog, group, page) = (writer.reserve(), writer.reserve(), writer.reserve());
        let (contents, unused) = (writer.reserve(), writer.reserve());
        assert_eq!((catalog, group, page, contents, unused), (1, 2, 3, 4, 5));
        writer.stream(contents, &Dict::default(), b"q Q").unwrap();
        writer
            .object(page, &parse(b"<< /Type /Page /Contents 4 0 R >>"))
            .unwrap();
        // A number can be written once, and only when it was reserved.
        assert!(writer.object(page, &Object::Null).is_err());
        assert!(writer.object(6, &Object::Null).is_err());
        assert!(writer.object(0, &Object::Null).is_err());
        writer.finish(catalog, group, &[page]).unwrap();

        let text = String::from_utf8_lossy(&file).into_owned();
        assert!(text.contains("4 0 obj\n<</Length 3>>\nstream\nq Q\nendstream\nendobj\n"));
        assert!(text.contains("2 0 obj\n<</Type /Pages/Kids [3 0 R]/Count 1>>\nendobj\n"));
        let table = file
            .windows(5)
            .position(|bytes| bytes == b"xref\n")
            .unwrap();
        let lines: Vec<&str> = text[text.find("xref\n").unwrap()..].split('\n').collect();
        assert_eq!(lines[1], "0 6");
        assert_eq!(lines[2], "0000000000 65535 f ");
        // The stream came first, right after the two lines at the top.
        assert_eq!(lines[6], format!("{:010} 00000 n ", HEADER.len()));
        // A number that was reserved and never written is not in use.
        assert_eq!(lines[7], "0000000000 65535 f ");
        assert!(lines[2..8].iter().all(|line| line.len() == 19));
        assert_eq!(lines[9], "<< /Size 6 /Root 1 0 R >>");
        assert_eq!(lines[11].parse(), Ok(table));
        assert_eq!(lines[12], "%%EOF");
    }
}
