//! The pages of a PDF, in reading order.

use std::collections::HashSet;

use super::document::Document;
use super::object::{Bad, Dict, Object};
use crate::theme::convert::{PDF_MAX_DEPTH, PDF_MAX_PAGES};

/// What a page takes from the groups it is in when it does not say it
/// itself.
const INHERITED: [&str; 4] = ["Resources", "MediaBox", "CropBox", "Rotate"];

pub struct Page {
    /// The number of the page object.
    pub number: u32,
    /// The values the page has through its groups.
    pub inherited: Dict,
}

pub struct Pages {
    pub pages: Vec<Page>,
    /// The objects that make the file one whole: every page, the groups
    /// they are in, and the first object. A copy of a page takes these
    /// along only when it is asked to, or one link between pages would
    /// drag in the whole file.
    pub frame: HashSet<u32>,
}

pub fn read(document: &Document) -> Result<Pages, Bad> {
    let pointer = |dict: &Dict, key| dict.get(key).and_then(Object::as_reference);
    let root = pointer(document.trailer(), "Root").ok_or(Bad::Damaged)?;
    let catalog = document.load(root)?;
    let top = catalog
        .as_dict()
        .and_then(|catalog| pointer(catalog, "Pages"));

    let mut found = Pages {
        pages: Vec::new(),
        frame: HashSet::from([root]),
    };
    // Depth first, with the children of a group in their own order.
    let mut waiting = vec![(top.ok_or(Bad::Damaged)?, Dict::default(), 0)];
    while let Some((number, inherited, depth)) = waiting.pop() {
        // Nothing is in the tree twice.
        if !found.frame.insert(number) || depth > PDF_MAX_DEPTH {
            return Err(Bad::Damaged);
        }
        let Object::Dict(node) = document.load(number)? else {
            return Err(Bad::Damaged);
        };
        let Some(kids) = node.get("Kids") else {
            if found.pages.len() == PDF_MAX_PAGES {
                return Err(Bad::TooLarge);
            }
            found.pages.push(Page { number, inherited });
            continue;
        };
        let Object::Array(kids) = document.resolve(kids)? else {
            return Err(Bad::Damaged);
        };
        let mut passed_on = inherited;
        for key in INHERITED {
            if let Some(value) = node.get(key) {
                passed_on.set(key.as_bytes(), value.clone());
            }
        }
        for kid in kids.iter().rev() {
            let kid = kid.as_reference().ok_or(Bad::Damaged)?;
            waiting.push((kid, passed_on.clone(), depth + 1));
        }
    }
    if found.pages.is_empty() {
        return Err(Bad::Damaged);
    }
    Ok(found)
}
