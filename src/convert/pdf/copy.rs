//! Taking pages out of one PDF into another, with everything they need
//! and nothing else.

use std::collections::HashMap;
use std::io::{self, Write};

use super::document::Document;
use super::object::{Bad, Object};
use super::pages::{Page, Pages};
use super::writer::Writer;
use crate::strings::Text;

/// What a page says about the file it was in, which is not true in
/// another file: its group, its place in the reading structure, and the
/// threads of articles that run through it.
const LEFT_BEHIND: [&str; 3] = ["Parent", "StructParents", "B"];

pub fn cannot_write(_: io::Error) -> Text {
    Text::ConvertCannotWrite
}

pub struct Copier<'a, W: Write> {
    document: &'a Document,
    pages: &'a Pages,
    writer: &'a mut Writer<W>,
    /// The new number of every object that comes along.
    numbers: HashMap<u32, u32>,
    /// Objects that have a new number but are not written yet.
    waiting: Vec<(u32, u32)>,
}

impl<'a, W: Write> Copier<'a, W> {
    pub fn new(document: &'a Document, pages: &'a Pages, writer: &'a mut Writer<W>) -> Self {
        let (numbers, waiting) = (HashMap::new(), Vec::new());
        Self {
            document,
            pages,
            writer,
            numbers,
            waiting,
        }
    }

    /// Says that this page comes along, and returns its new number.
    /// Pages that link to it will then still find it.
    pub fn include(&mut self, page: &Page) -> u32 {
        let number = self.writer.reserve();
        self.numbers.insert(page.number, number);
        number
    }

    /// Writes an included page as a child of the group `parent`, and
    /// everything the page points to that was not written before.
    pub fn page(&mut self, page: &Page, parent: u32) -> Result<(), Text> {
        let number = self.numbers.get(&page.number).copied();
        let number = number.ok_or(Text::ConvertFailed)?;
        let Object::Dict(mut dict) = self.document.load(page.number)? else {
            return Err(Bad::Damaged.into());
        };
        // What the page had through its groups, it now says itself.
        for (key, value) in page.inherited.entries() {
            if !dict.entries().any(|(name, _)| name == key) {
                dict.set(key, value.clone());
            }
        }
        for key in LEFT_BEHIND {
            dict.remove(key);
        }
        let mut object = Object::Dict(dict);
        self.renumber(&mut object);
        if let Object::Dict(dict) = &mut object {
            dict.set(b"Type", Object::name("Page"));
            dict.set(b"Parent", Object::Reference(parent));
        }
        self.writer.object(number, &object).map_err(cannot_write)?;

        while let Some((old, new)) = self.waiting.pop() {
            let mut object = self.document.load(old)?;
            // The writer counts the bytes itself. A length that was kept
            // in an object of its own would otherwise come along unused.
            if let Object::Stream(dict, _) = &mut object {
                dict.remove("Length");
            }
            self.renumber(&mut object);
            let written = match &object {
                Object::Stream(dict, range) => {
                    let bytes = self.document.bytes(range.clone());
                    self.writer.stream(new, dict, bytes)
                }
                other => self.writer.object(new, other),
            };
            written.map_err(cannot_write)?;
        }
        Ok(())
    }

    /// Gives every pointer in an object the number its target has in
    /// the new file. A pointer to something that stays behind becomes
    /// nothing, which is what a pointer to a missing object means.
    fn renumber(&mut self, object: &mut Object) {
        match object {
            Object::Reference(number) => match self.new_number(*number) {
                Some(new) => *number = new,
                None => *object = Object::Null,
            },
            Object::Array(items) => items.iter_mut().for_each(|item| self.renumber(item)),
            Object::Dict(dict) | Object::Stream(dict, _) => {
                dict.values_mut().for_each(|value| self.renumber(value));
            }
            _ => {}
        }
    }

    fn new_number(&mut self, old: u32) -> Option<u32> {
        if let Some(&new) = self.numbers.get(&old) {
            return Some(new);
        }
        // Pages come along only when asked for, and the groups they
        // were in never do: one link would pull in the whole file.
        if self.pages.frame.contains(&old) || !self.document.has(old) {
            return None;
        }
        let new = self.writer.reserve();
        self.numbers.insert(old, new);
        self.waiting.push((old, new));
        Some(new)
    }
}
