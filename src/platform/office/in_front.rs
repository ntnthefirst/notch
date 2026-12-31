//! The document the user has open in Office: where its file is.
//!
//! Only a program that already runs is asked, through the table in which
//! Windows keeps the objects of running programs. Nothing is started, and
//! nothing of the user is changed, saved or closed.

use std::path::{Path, PathBuf};

use windows::Win32::Foundation::E_FAIL;
use windows::Win32::System::Com::CLSIDFromProgID;
use windows::Win32::System::Ole::GetActiveObject;
use windows::core::{BSTR, Error, HSTRING, IUnknown, Result};

use super::Program;
use crate::platform::dispatch::Object;

/// The document in front in a program of Office.
#[derive(Clone, PartialEq, Eq)]
pub struct InFront {
    /// Its file on this PC. `None` for one that was never saved, or that
    /// is only on the internet.
    pub file: Option<PathBuf>,
    /// The file holds everything the user sees.
    pub saved: bool,
}

/// What a program calls the document in front.
const fn active(program: Program) -> &'static str {
    match program {
        Program::Word => "ActiveDocument",
        Program::Excel => "ActiveWorkbook",
        Program::PowerPoint => "ActivePresentation",
    }
}

/// Asks the running program for its document. Fails when it does not run
/// or has nothing open. The calling thread must have entered COM, and
/// waits for as long as the program takes to answer.
pub fn document_in_front(program: Program) -> Result<InFront> {
    // SAFETY: the name is a null-terminated string that outlives the call.
    let class = unsafe { CLSIDFromProgID(&HSTRING::from(program.name())) }?;
    let mut running: Option<IUnknown> = None;
    // SAFETY: the class id and the place for the object are valid for the
    // call, and the object that comes back is owned by `running`.
    unsafe { GetActiveObject(&class, None, &mut running) }?;
    let running = running.ok_or_else(|| Error::from_hresult(E_FAIL))?;
    ask(program, &Object::running(&running)?)
}

fn ask(program: Program, app: &Object) -> Result<InFront> {
    let document = app.child(active(program))?;
    // One that was never saved is in no folder, but does have a name. While
    // it is still empty Office calls it saved, as there is nothing to lose.
    let folder = BSTR::try_from(&document.get("Path")?)?;
    let is_new = folder.is_empty();
    let file = if is_new {
        None
    } else {
        let name = BSTR::try_from(&document.get("FullName")?)?;
        Some(PathBuf::from(name.to_string())).filter(|file| is_here(file))
    };
    Ok(InFront {
        file,
        saved: !is_new && bool::try_from(&document.get("Saved")?)?,
    })
}

/// Whether this is a file, and not the address of one on the internet.
fn is_here(file: &Path) -> bool {
    file.is_absolute()
}

#[cfg(test)]
mod tests {
    use windows::Win32::Foundation::DISP_E_MEMBERNOTFOUND;
    use windows::core::VARIANT;

    use super::super::instance::played::Script;
    use super::*;

    const FILE: &str = r"C:\Sample\Verslag.docx";

    fn found(folder: &str, name: &str, saved: VARIANT) -> InFront {
        let script = Script::with_open(1)
            .give("Path", BSTR::from(folder).into())
            .give("FullName", BSTR::from(name).into())
            .give("Saved", saved);
        let found = ask(Program::Word, &script.app()).unwrap();
        // It only looks: nothing was called and nothing was set.
        assert_eq!(script.log(), Vec::<String>::new());
        found
    }

    #[test]
    fn a_saved_document_says_where_it_is() {
        let document = found(r"C:\Sample", FILE, true.into());
        assert_eq!(document.file, Some(PathBuf::from(FILE)));
        assert!(document.saved);
        // PowerPoint says it with a number.
        assert!(found(r"C:\Sample", FILE, (-1).into()).saved);
        assert!(!found(r"C:\Sample", FILE, 0.into()).saved);
    }

    #[test]
    fn one_without_a_file_on_this_pc_has_no_path() {
        let new = found("", "Document1", true.into());
        assert_eq!(new.file, None);
        assert!(!new.saved);
        let there = "https://example.org/docs/Verslag.docx";
        let online = found("https://example.org/docs", there, true.into());
        assert_eq!(online.file, None);
    }

    #[test]
    fn a_program_without_a_document_is_an_error() {
        for program in [Program::Word, Program::Excel, Program::PowerPoint] {
            let script = Script::with_open(0).fail(active(program), DISP_E_MEMBERNOTFOUND, 1);
            assert!(ask(program, &script.app()).is_err());
        }
    }
}
