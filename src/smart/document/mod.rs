//! The document that is open in Word, Excel or PowerPoint, for the offer
//! to save it as a PDF.
//!
//! Office sits behind [`OpenDocument`]. A test profile gets the fake, so
//! no test ever talks to the Office of the user.

#[cfg(any(test, feature = "dev"))]
pub mod fake;
mod system;

pub use system::SystemDocument;

use std::path::PathBuf;

use super::context::{self, AppClass};
pub use crate::platform::office::Program;
use crate::strings::{Lang, Text};

/// Why there is no file to convert.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoDocument {
    /// The program has no document open, does not answer, or its document
    /// is not a file on this PC.
    NotFound,
    /// The document was never saved, or was changed since.
    NotSaved,
}

impl NoDocument {
    /// A short sentence for the user.
    pub const fn sentence(self, lang: Lang) -> &'static str {
        match self {
            Self::NotFound => Text::DocumentNotFound.get(lang),
            Self::NotSaved => Text::DocumentNotSaved.get(lang),
        }
    }
}

/// Asks a running program of Office for its document.
pub trait OpenDocument: Send + Sync {
    /// The file of the document in front in `program`. It never starts the
    /// program and changes nothing in it. The program answers, so this
    /// belongs on a worker thread.
    fn find(&self, program: Program) -> Result<PathBuf, NoDocument>;
}

/// The program of Office behind a window, if it is one.
pub fn program_of(process: &str, window_class: &str) -> Option<Program> {
    match context::classify(process, window_class) {
        AppClass::Word => Some(Program::Word),
        AppClass::Excel => Some(Program::Excel),
        AppClass::PowerPoint => Some(Program::PowerPoint),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::fake::FakeDocument;
    use super::*;

    #[test]
    fn the_window_says_which_program_to_ask() {
        assert_eq!(program_of("WINWORD.EXE", "OpusApp"), Some(Program::Word));
        assert_eq!(program_of("excel", ""), Some(Program::Excel));
        assert_eq!(program_of("POWERPNT.EXE", ""), Some(Program::PowerPoint));
        assert_eq!(program_of("notepad.exe", "Notepad"), None);
    }

    #[test]
    fn the_fake_answers_what_it_was_given_and_counts() {
        let scene = FakeDocument::new();
        assert_eq!(scene.find(Program::Word), Err(NoDocument::NotFound));
        let file = PathBuf::from(r"C:\Sample\a.docx");
        scene.put(Ok(file.clone()));
        assert_eq!(scene.find(Program::Excel), Ok(file));
        assert_eq!(scene.asked(), [Program::Word, Program::Excel]);
    }

    #[test]
    fn both_reasons_are_a_sentence_of_their_own() {
        for lang in Lang::ALL {
            let [one, other] =
                [NoDocument::NotFound, NoDocument::NotSaved].map(|why| why.sentence(lang));
            assert_ne!(one, other);
            assert!(one.ends_with('.') && other.ends_with('.'));
        }
    }
}
