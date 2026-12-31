//! The Office of the user.

use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::thread;

use super::{NoDocument, OpenDocument, Program};
use crate::platform::com::{Apartment, Threading};
use crate::platform::office::document_in_front;
use crate::theme::convert::OFFICE_ANSWER_TIMEOUT;

/// The document that is open in the user's own Office. Making it asks
/// nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemDocument;

impl OpenDocument for SystemDocument {
    fn find(&self, program: Program) -> Result<PathBuf, NoDocument> {
        let (tell, told) = channel();
        // Office shows a question or hangs now and then, and a call to it
        // cannot be taken back. It is made on a thread that nobody waits
        // for longer than this; that ends when Office answers after all.
        thread::Builder::new()
            .name("notch-document".to_owned())
            .spawn(move || {
                let _ = tell.send(ask(program));
            })
            .map_err(|_| NoDocument::NotFound)?;
        let answer = told.recv_timeout(OFFICE_ANSWER_TIMEOUT);
        answer.unwrap_or(Err(NoDocument::NotFound))
    }
}

fn ask(program: Program) -> Result<PathBuf, NoDocument> {
    let _com = Apartment::enter(Threading::Multi).map_err(|_| NoDocument::NotFound)?;
    let document = document_in_front(program).map_err(|_| NoDocument::NotFound)?;
    match document.file {
        // The file would give a PDF of what was there before.
        _ if !document.saved => Err(NoDocument::NotSaved),
        Some(file) => Ok(file),
        None => Err(NoDocument::NotFound),
    }
}
