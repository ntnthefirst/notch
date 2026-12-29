//! Small PDFs for tests, put together by hand, so that the reader is
//! checked against the format and not against the writer of this
//! program.

use std::fmt::Write as _;

use super::document::Document;
use super::object::Object;
use super::pages::{self, Page};

const HEADER: &[u8] = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n";
const PAGE_OBJECTS: u32 = 4;
const FIRST_PAGE: u32 = 10;

enum Body {
    Plain(String),
    /// A table and its bytes. With `far_length` the length of the bytes
    /// is kept in the object with that number.
    Stream {
        dict: String,
        data: Vec<u8>,
        far_length: Option<u32>,
    },
}

/// The objects of a PDF, before they are laid out in a file.
pub struct Sample {
    objects: Vec<(u32, Body)>,
    /// Added to the table at the end of the file.
    pub trailer_extra: String,
}

/// The number of the object for page `index`, counted from zero.
pub const fn page_number(index: usize) -> u32 {
    FIRST_PAGE + PAGE_OBJECTS * index as u32
}

impl Sample {
    /// A file with one page per label, which shows that label.
    ///
    /// The pages sit two groups deep and take their size from the outer
    /// group and their font from the inner one. The second page has a
    /// size of its own. Every page links to the next one, and every
    /// other page keeps the length of its contents in another object.
    pub fn with_pages(labels: &[&str]) -> Self {
        let count = labels.len();
        let kids: String = (0..count).fold(String::new(), |mut kids, index| {
            let _ = write!(kids, "{} 0 R ", page_number(index));
            kids
        });
        let inner = format!(
            "<< /Type /Pages /Parent 2 0 R /Kids [{kids}] /Count {count} \
             /Resources << /Font << /F1 4 0 R >> >> >>"
        );
        let outer =
            format!("<< /Type /Pages /Kids [3 0 R] /Count {count} /MediaBox [0 0 300 400] >>");
        let mut objects = vec![
            (
                1,
                Body::Plain("<< /Type /Catalog /Pages 2 0 R >>".to_owned()),
            ),
            (2, Body::Plain(outer)),
            (3, Body::Plain(inner)),
            (
                4,
                Body::Plain("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned()),
            ),
        ];
        for (index, label) in labels.iter().enumerate() {
            let page = page_number(index);
            let next = page_number((index + 1) % count);
            let size = if index == 1 {
                " /MediaBox [0 0 500 600]"
            } else {
                ""
            };
            let data = format!("BT /F1 24 Tf 40 300 Td ({label}) Tj ET").into_bytes();
            let far_length = (index % 2 == 1).then_some(page + 3);
            objects.push((
                page,
                Body::Plain(format!(
                    "<< /Type /Page /Parent 3 0 R /Contents {} 0 R /Annots [{} 0 R]{size} >>",
                    page + 1,
                    page + 2
                )),
            ));
            objects.push((page + 3, Body::Plain(data.len().to_string())));
            objects.push((
                page + 1,
                Body::Stream {
                    dict: String::new(),
                    data,
                    far_length,
                },
            ));
            objects.push((
                page + 2,
                Body::Plain(format!(
                    "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /P {page} 0 R \
                 /Dest [{next} 0 R /Fit] >>"
                )),
            ));
        }
        let trailer_extra = String::new();
        Self {
            objects,
            trailer_extra,
        }
    }

    /// Replaces or adds an object that is no stream.
    pub fn set(&mut self, number: u32, text: &str) {
        self.objects.retain(|(existing, _)| *existing != number);
        self.objects.push((number, Body::Plain(text.to_owned())));
    }

    fn last_number(&self) -> u32 {
        self.objects
            .iter()
            .map(|(number, _)| *number)
            .max()
            .unwrap()
    }

    /// The file with its table as text, the way it has always been.
    pub fn as_text(&self) -> Vec<u8> {
        let mut file = HEADER.to_vec();
        let mut places = vec![None; self.last_number() as usize + 1];
        for (number, body) in &self.objects {
            places[*number as usize] = Some(file.len());
            write_object(&mut file, *number, body);
        }
        let table = file.len();
        file.extend(format!("xref\n0 {}\n", places.len()).bytes());
        for place in &places {
            let line = match place {
                Some(place) => format!("{place:010} 00000 n \n"),
                None => "0000000000 65535 f \n".to_owned(),
            };
            file.extend(line.bytes());
        }
        let extra = &self.trailer_extra;
        let size = places.len();
        let end =
            format!("trailer\n<< /Size {size} /Root 1 0 R {extra} >>\nstartxref\n{table}\n%%EOF\n");
        file.extend(end.bytes());
        file
    }

    /// The file the newer way: what is no stream is packed together in
    /// one, and the table is a stream too, with its rows filtered.
    pub fn as_streams(&self) -> Vec<u8> {
        self.streams().0
    }

    /// The same, and where the table is.
    fn streams(&self) -> (Vec<u8>, usize) {
        let (pack, table) = (self.last_number() + 1, self.last_number() + 2);
        let mut file = HEADER.to_vec();
        let mut rows = vec![[0_u8; 7]; table as usize + 1];
        let (mut heads, mut bodies, mut packed) = (String::new(), String::new(), 0_u16);
        for (number, body) in &self.objects {
            let row = &mut rows[*number as usize];
            match body {
                Body::Plain(text) => {
                    let _ = write!(heads, "{number} {} ", bodies.len());
                    let _ = writeln!(bodies, "{text}");
                    *row = table_row(2, pack as usize, packed);
                    packed += 1;
                }
                Body::Stream { .. } => {
                    *row = table_row(1, file.len(), 0);
                    write_object(&mut file, *number, body);
                }
            }
        }
        rows[pack as usize] = table_row(1, file.len(), 0);
        let dict = format!(
            "/Type /ObjStm /N {packed} /First {} /Filter /FlateDecode",
            heads.len()
        );
        let data = zlib_stored(format!("{heads}{bodies}").as_bytes());
        write_object(
            &mut file,
            pack,
            &Body::Stream {
                dict,
                data,
                far_length: None,
            },
        );

        let place = file.len();
        rows[table as usize] = table_row(1, place, 0);
        let extra = &self.trailer_extra;
        let dict = format!(
            "/Type /XRef /Size {} /Root 1 0 R /W [1 4 2] /Filter /FlateDecode \
             /DecodeParms << /Predictor 12 /Columns 7 >> {extra}",
            table + 1
        );
        let data = zlib_stored(&filter_up(&rows));
        write_object(
            &mut file,
            table,
            &Body::Stream {
                dict,
                data,
                far_length: None,
            },
        );
        file.extend(format!("startxref\n{place}\n%%EOF\n").bytes());
        (file, place)
    }

    /// A file for old and new readers: a table as text that names only
    /// the first object, and beside it the table as a stream.
    pub fn as_hybrid(&self) -> Vec<u8> {
        let (mut file, beside) = self.streams();
        let table = file.len();
        let end = format!(
            "xref\n0 1\n0000000000 65535 f \ntrailer\n<< /Size 1 /Root 1 0 R \
             /XRefStm {beside} >>\nstartxref\n{table}\n%%EOF\n"
        );
        file.extend(end.bytes());
        file
    }
}

fn write_object(file: &mut Vec<u8>, number: u32, body: &Body) {
    file.extend(format!("{number} 0 obj\n").bytes());
    match body {
        Body::Plain(text) => file.extend(text.bytes()),
        Body::Stream {
            dict,
            data,
            far_length,
        } => {
            let length = match far_length {
                Some(number) => format!("{number} 0 R"),
                None => data.len().to_string(),
            };
            file.extend(format!("<< {dict} /Length {length} >>\nstream\n").bytes());
            file.extend(data);
            file.extend(b"\nendstream");
        }
    }
    file.extend(b"\nendobj\n");
}

/// A row of the table stream: the kind of entry and its two numbers.
fn table_row(kind: u8, second: usize, third: u16) -> [u8; 7] {
    let (second, third) = ((second as u32).to_be_bytes(), third.to_be_bytes());
    [
        kind, second[0], second[1], second[2], second[3], third[0], third[1],
    ]
}

/// Every row as its difference with the row above, the way PNG does it.
fn filter_up(rows: &[[u8; 7]]) -> Vec<u8> {
    let mut filtered = Vec::new();
    let mut above = [0_u8; 7];
    for row in rows {
        filtered.push(2);
        filtered.extend((0..7).map(|at| row[at].wrapping_sub(above[at])));
        above = *row;
    }
    filtered
}

/// Bytes in the wrapping of zlib without making them any smaller.
pub fn zlib_stored(data: &[u8]) -> Vec<u8> {
    let mut packed = vec![0x78, 0x01];
    let mut blocks = data.chunks(usize::from(u16::MAX)).peekable();
    if blocks.peek().is_none() {
        packed.extend([1, 0, 0, 0xFF, 0xFF]);
    }
    while let Some(block) = blocks.next() {
        let length = block.len() as u16;
        packed.push(u8::from(blocks.peek().is_none()));
        packed.extend(length.to_le_bytes());
        packed.extend((!length).to_le_bytes());
        packed.extend(block);
    }
    let (mut low, mut high) = (1_u32, 0_u32);
    for &byte in data {
        low = (low + u32::from(byte)) % 65_521;
        high = (high + low) % 65_521;
    }
    packed.extend((high << 16 | low).to_be_bytes());
    packed
}

/// Saves a file again the way programs do: the changed objects and a new
/// table are put behind what was there, which stays as it is.
pub fn saved_again(mut file: Vec<u8>, changes: &[(u32, &str)]) -> Vec<u8> {
    let text = String::from_utf8_lossy(&file).into_owned();
    let mark = text.rfind("startxref").unwrap();
    let before: usize = text[mark + 9..]
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap();
    let mut lines = String::new();
    for (number, body) in changes {
        let _ = writeln!(lines, "{number} 1\n{:010} 00000 n ", file.len());
        write_object(&mut file, *number, &Body::Plain((*body).to_owned()));
    }
    let table = file.len();
    let end = format!(
        "xref\n{lines}trailer\n<< /Size 99 /Root 1 0 R /Prev {before} >>\n\
         startxref\n{table}\n%%EOF\n"
    );
    file.extend(end.bytes());
    file
}

/// What the pages of a file show, in order: the text each one draws.
pub fn labels(file: &[u8]) -> Vec<String> {
    let document = Document::new(file.to_vec()).unwrap();
    let found = pages::read(&document).unwrap();
    found
        .pages
        .iter()
        .map(|page| label(&document, page))
        .collect()
}

pub fn label(document: &Document, page: &Page) -> String {
    let page = document.load(page.number).unwrap();
    let contents = page.as_dict().unwrap().get("Contents").unwrap();
    let Object::Stream(_, range) = document.resolve(contents).unwrap() else {
        panic!("contents that are no stream");
    };
    let text = String::from_utf8_lossy(document.bytes(range)).into_owned();
    let (from, to) = (text.find('(').unwrap(), text.rfind(')').unwrap());
    text[from + 1..to].to_owned()
}
