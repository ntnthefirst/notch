//! One PDF into a file for every page.

use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use super::copy::{Copier, cannot_write};
use super::document::Document;
use super::pages::{self, Page, Pages};
use super::writer::Writer;
use crate::convert::job::{Engine, Stop, Task};
use crate::convert::output::{PartFolder, place};
use crate::convert::plan::part_name;
use crate::strings::Text;

/// Writes every page of a PDF as a PDF of its own, together in a new
/// folder beside the original.
pub struct Split {
    input: PathBuf,
}

impl Split {
    pub const fn new(input: PathBuf) -> Self {
        Self { input }
    }
}

impl Engine for Split {
    fn run(&self, task: &Task) -> Result<Vec<PathBuf>, Stop> {
        let (folder, stem) = place(&self.input).ok_or(Text::ConvertNothing)?;
        let document = super::open(&self.input)?;
        let pages = pages::read(&document).map_err(Text::from)?;
        let count = pages.pages.len();
        if count < 2 {
            return Err(Text::ConvertPdfOnePage.into());
        }
        let mut parts = PartFolder::create(&folder, &stem).map_err(cannot_write)?;
        for (index, page) in pages.pages.iter().enumerate() {
            task.check()?;
            let path = parts.file(&part_name(&stem, index + 1, count, "pdf"));
            one_page(&document, &pages, page, &path)?;
            task.progress((index + 1) as f32 / count as f32);
        }
        Ok(vec![parts.keep().map_err(cannot_write)?])
    }
}

fn one_page(document: &Document, pages: &Pages, page: &Page, path: &Path) -> Result<(), Text> {
    let file = File::create_new(path).map_err(cannot_write)?;
    let mut writer = Writer::new(BufWriter::new(file)).map_err(cannot_write)?;
    let (catalog, group) = (writer.reserve(), writer.reserve());
    let mut copier = Copier::new(document, pages, &mut writer);
    let number = copier.include(page);
    copier.page(page, group)?;
    writer
        .finish(catalog, group, &[number])
        .map_err(cannot_write)
}
