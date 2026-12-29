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
/// folder beside the original. Several PDFs each get their own folder.
pub struct Split {
    inputs: Vec<PathBuf>,
}

impl Split {
    pub const fn new(inputs: Vec<PathBuf>) -> Self {
        Self { inputs }
    }
}

impl Engine for Split {
    fn run(&self, task: &Task) -> Result<Vec<PathBuf>, Stop> {
        if self.inputs.is_empty() {
            return Err(Text::ConvertNothing.into());
        }
        // No folder gets its real name before every file is split.
        let mut folders = Vec::new();
        for (index, input) in self.inputs.iter().enumerate() {
            let (folder, stem) = place(input).ok_or(Text::ConvertNothing)?;
            let document = super::open(input)?;
            let pages = pages::read(&document).map_err(Text::from)?;
            let count = pages.pages.len();
            if count < 2 {
                return Err(Text::ConvertPdfOnePage.into());
            }
            let mut parts = PartFolder::create(&folder, &stem).map_err(cannot_write)?;
            for (done, page) in pages.pages.iter().enumerate() {
                task.check()?;
                let path = parts.file(&part_name(&stem, done + 1, count, "pdf"));
                one_page(&document, &pages, page, &path)?;
                let share = (done + 1) as f32 / count as f32;
                task.progress_in(index, self.inputs.len(), share);
            }
            folders.push(parts);
        }
        let keep = |parts: PartFolder| parts.keep().map_err(|error| cannot_write(error).into());
        folders.into_iter().map(keep).collect()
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
