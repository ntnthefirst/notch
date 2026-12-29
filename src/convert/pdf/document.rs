//! A PDF that was read into memory, and its objects by number.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use super::filter;
use super::lexer::{Lexer, Token};
use super::object::{Bad, Dict, Object};
use super::parser;
use super::xref::{self, Entry, Table};
use crate::theme::convert::{PDF_HEADER_WINDOW, PDF_MAX_DEPTH};

pub struct Document {
    data: Vec<u8>,
    table: Table,
    /// The streams of packed objects that were unpacked so far.
    packs: RefCell<HashMap<u32, Rc<Pack>>>,
}

/// A stream that holds other objects, unpacked.
struct Pack {
    bytes: Vec<u8>,
    /// The number of every object in it and where it starts.
    places: Vec<(u32, usize)>,
}

impl Document {
    /// Reads the table of a PDF. Objects are read when asked for.
    pub fn new(mut data: Vec<u8>) -> Result<Self, Bad> {
        const MARK: &[u8] = b"%PDF-";
        let window = &data[..data.len().min(PDF_HEADER_WINDOW)];
        let start = window.windows(MARK.len()).position(|bytes| bytes == MARK);
        // Places in the file count from its first line, also when
        // something else was put in front of it.
        data.drain(..start.ok_or(Bad::Damaged)?);
        let table = xref::read(&data)?;
        if table.locked {
            return Err(Bad::Locked);
        }
        let packs = RefCell::default();
        Ok(Self { data, table, packs })
    }

    pub const fn trailer(&self) -> &Dict {
        &self.table.trailer
    }

    /// Whether there is an object with this number.
    pub fn has(&self, number: u32) -> bool {
        !matches!(self.table.entries.get(&number), None | Some(Entry::Free))
    }

    /// The bytes of a stream that [`Document::load`] returned.
    pub fn bytes(&self, range: Range<usize>) -> &[u8] {
        &self.data[range]
    }

    /// The object with this number. A number that is not in use stands
    /// for nothing, as the format says.
    pub fn load(&self, number: u32) -> Result<Object, Bad> {
        let length_of = |number: u32| self.plain(number).and_then(|length| length.as_index());
        self.load_with(number, &length_of)
    }

    fn load_with(
        &self,
        number: u32,
        length_of: &dyn Fn(u32) -> Option<usize>,
    ) -> Result<Object, Bad> {
        match self.table.entries.get(&number) {
            None | Some(Entry::Free) => Ok(Object::Null),
            Some(&Entry::At(offset)) => {
                let (found, object) = parser::numbered(&self.data, offset, length_of)?;
                if found == number {
                    Ok(object)
                } else {
                    Err(Bad::Damaged)
                }
            }
            Some(&Entry::Packed { stream, index }) => self.pack(stream)?.object(number, index),
        }
    }

    /// An object that needs no other object to be read, which is what
    /// the length of a stream is.
    fn plain(&self, number: u32) -> Option<Object> {
        self.load_with(number, &|_| None).ok()
    }

    /// What this object is, behind any pointers.
    pub fn resolve(&self, object: &Object) -> Result<Object, Bad> {
        let mut current = object.clone();
        for _ in 0..PDF_MAX_DEPTH {
            match current {
                Object::Reference(number) => current = self.load(number)?,
                other => return Ok(other),
            }
        }
        Err(Bad::Damaged)
    }

    fn pack(&self, stream: u32) -> Result<Rc<Pack>, Bad> {
        if let Some(pack) = self.packs.borrow().get(&stream) {
            return Ok(Rc::clone(pack));
        }
        // A stream of objects is never itself packed in one.
        let Some(&Entry::At(offset)) = self.table.entries.get(&stream) else {
            return Err(Bad::Damaged);
        };
        let (found, object) = parser::numbered(&self.data, offset, &|_| None)?;
        let Object::Stream(dict, range) = object else {
            return Err(Bad::Damaged);
        };
        let number = |key| dict.get(key).and_then(Object::as_index);
        let (Some(count), Some(first), true) = (number("N"), number("First"), found == stream)
        else {
            return Err(Bad::Damaged);
        };
        let bytes = filter::decode(&dict, &self.data[range])?;
        let mut places = Vec::new();
        let mut lexer = Lexer::new(&bytes, 0);
        // A count that is too high runs into the end of the bytes.
        for _ in 0..count {
            let (Token::Integer(number), Token::Integer(offset)) = (lexer.token()?, lexer.token()?)
            else {
                return Err(Bad::Damaged);
            };
            let number = u32::try_from(number).map_err(|_| Bad::Damaged)?;
            let offset = usize::try_from(offset).map_err(|_| Bad::Damaged)?;
            places.push((number, first.checked_add(offset).ok_or(Bad::Damaged)?));
        }
        let pack = Rc::new(Pack { bytes, places });
        self.packs.borrow_mut().insert(stream, Rc::clone(&pack));
        Ok(pack)
    }
}

impl Pack {
    fn object(&self, number: u32, index: usize) -> Result<Object, Bad> {
        let is_it = |place: &&(u32, usize)| place.0 == number;
        let stated = self.places.get(index).filter(is_it);
        let place = stated.or_else(|| self.places.iter().find(is_it));
        let &(_, offset) = place.ok_or(Bad::Damaged)?;
        if offset > self.bytes.len() {
            return Err(Bad::Damaged);
        }
        parser::object(&mut Lexer::new(&self.bytes, offset))
    }
}
