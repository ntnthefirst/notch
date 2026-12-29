//! Several PDFs into one, page after page.

use std::fs::File;
use std::io::BufWriter;
use std::path::PathBuf;

use super::copy::{Copier, cannot_write};
use super::pages;
use super::writer::Writer;
use crate::convert::job::{Engine, Stop, Task};
use crate::convert::output::{PartFile, place};
use crate::strings::{Lang, Text};

/// Puts the pages of every PDF, in the order given, into one new PDF
/// beside the first.
pub struct Merge {
    inputs: Vec<PathBuf>,
    /// What the new file is called, before its extension.
    name: &'static str,
}

impl Merge {
    pub fn new(inputs: Vec<PathBuf>, lang: Lang) -> Self {
        let name = Text::ConvertMergedName.get(lang);
        Self { inputs, name }
    }
}

impl Engine for Merge {
    fn run(&self, task: &Task) -> Result<Vec<PathBuf>, Stop> {
        let [first, _, ..] = self.inputs.as_slice() else {
            return Err(Text::ConvertNothing.into());
        };
        let (folder, _) = place(first).ok_or(Text::ConvertNothing)?;
        let part = PartFile::create(&folder, self.name, "pdf").map_err(cannot_write)?;
        // Declared after the part file, so the file is closed before a
        // failure removes it.
        let file = File::create(part.path()).map_err(cannot_write)?;
        let mut writer = Writer::new(BufWriter::new(file)).map_err(cannot_write)?;
        let (catalog, group) = (writer.reserve(), writer.reserve());

        let mut kids = Vec::new();
        for (index, input) in self.inputs.iter().enumerate() {
            task.check()?;
            let document = super::open(input)?;
            let pages = pages::read(&document).map_err(Text::from)?;
            let mut copier = Copier::new(&document, &pages, &mut writer);
            // All pages are announced first: a link to a later page of
            // the same file then lands on its copy.
            let numbers: Vec<u32> = pages
                .pages
                .iter()
                .map(|page| copier.include(page))
                .collect();
            for (done, page) in pages.pages.iter().enumerate() {
                task.check()?;
                copier.page(page, group)?;
                let share = (done + 1) as f32 / pages.pages.len() as f32;
                task.progress_in(index, self.inputs.len(), share);
            }
            kids.extend(numbers);
        }
        writer.finish(catalog, group, &kids).map_err(cannot_write)?;
        Ok(vec![part.keep().map_err(cannot_write)?])
    }
}
