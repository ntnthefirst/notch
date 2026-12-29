//! PDF files at the level of their objects: enough of the format to take
//! pages out of files and put them into new ones, without ever drawing
//! or changing a page.

mod book;
mod copy;
#[cfg(test)]
mod copy_tests;
mod document;
mod filter;
pub mod images;
#[cfg(test)]
mod images_tests;
mod inflate;
mod jpeg;
mod lexer;
pub mod merge;
mod object;
mod pages;
mod parser;
pub mod render;
#[cfg(test)]
mod render_tests;
pub mod split;
#[cfg(test)]
mod testing;
#[cfg(test)]
mod tests;
mod writer;
mod xref;

use std::fs::File;
use std::io::Read;
use std::path::Path;

use self::document::Document;
use self::object::Bad;
use crate::strings::Text;
use crate::theme::convert::PDF_MAX_BYTES;

impl From<Bad> for Text {
    fn from(bad: Bad) -> Self {
        match bad {
            Bad::Damaged => Self::ConvertPdfDamaged,
            Bad::Locked => Self::ConvertPdfLocked,
            Bad::TooLarge => Self::ConvertPdfTooLarge,
        }
    }
}

/// Reads the PDF at this path, or says in a sentence why not.
fn open(path: &Path) -> Result<Document, Text> {
    let mut file = File::open(path).map_err(|_| Text::ConvertCannotRead)?;
    let size = file.metadata().map_err(|_| Text::ConvertCannotRead)?.len();
    if size > PDF_MAX_BYTES {
        return Err(Text::ConvertPdfTooLarge);
    }
    let mut data = Vec::new();
    file.read_to_end(&mut data)
        .map_err(|_| Text::ConvertCannotRead)?;
    Ok(Document::new(data)?)
}
