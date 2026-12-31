//! The user's own Office, driven without ever showing it.
//!
//! Word, Excel and PowerPoint are started through their automation
//! names, kept invisible, told to ask nothing and to run no macros, and
//! given one document at a time, opened read-only. Word and Excel start
//! a process of their own for this, which is quit again. PowerPoint only
//! ever runs once: when the user has it open it is joined, its own
//! presentations are left alone and it is not quit.

use std::cell::Cell;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::thread;
use std::time::Instant;

use windows::Win32::Foundation::E_FAIL;
use windows::core::{BSTR, Error, Result, VARIANT};

use super::{Begun, Program, begun, end, is_used, registered, running};
use crate::platform::dispatch::Object;
use crate::theme::convert::{OFFICE_POLL, PROCESS_KILL_WAIT};

#[cfg(test)]
pub(super) mod played;
#[cfg(test)]
mod tests;

/// A password no document has. Given one, Office fails on a protected
/// document instead of asking the user for the real one.
const NO_PASSWORD: &str = "\u{7f}";

/// The values of Office for the settings used here.
mod value {
    /// `msoAutomationSecurityForceDisable`: no macro runs.
    pub const MACROS_OFF: i32 = 3;
    /// `msoAutomationSecurityByUI`: macros as the user set them.
    pub const MACROS_AS_SET: i32 = 2;
    /// `wdAlertsNone` and `wdAlertsAll`.
    pub const WORD_SILENT: i32 = 0;
    pub const WORD_ASKING: i32 = -1;
    /// `ppAlertsNone` and `ppAlertsAll`.
    pub const POWERPOINT_SILENT: i32 = 1;
    pub const POWERPOINT_ASKING: i32 = 2;
    /// `wdExportFormatPDF`, `xlTypePDF` and `ppSaveAsPDF`.
    pub const WORD_PDF: i32 = 17;
    pub const EXCEL_PDF: i32 = 0;
    pub const POWERPOINT_PDF: i32 = 32;
    /// `wdFormatDocumentDefault`: a Word document as Word writes it now.
    pub const WORD_DOCUMENT: i32 = 16;
    /// `wdDoNotSaveChanges`.
    pub const WORD_DISCARD: i32 = 0;
    /// `msoTrue` and `msoFalse`.
    pub const YES: i32 = -1;
    pub const NO: i32 = 0;
}

/// The collection of what a program has open.
const fn collection(program: Program) -> &'static str {
    match program {
        Program::Word => "Documents",
        Program::Excel => "Workbooks",
        Program::PowerPoint => "Presentations",
    }
}

/// A running program of Office. Dropping it quits the program, unless
/// someone else has something open in it.
pub struct Instance {
    program: Program,
    app: Object,
    begun: Begun,
    /// How to leave alerts and macros when the program stays open.
    /// `None` as long as nothing was changed.
    back: Option<(VARIANT, VARIANT)>,
    /// Documents that were opened here and would not close.
    left_open: Cell<i32>,
}

impl Instance {
    /// Starts the program hidden and quiet. `before` is what
    /// [`running`] said just before. The calling thread must have
    /// entered COM and keeps the instance.
    pub fn start(program: Program, before: &[u32]) -> Result<Self> {
        let known = registered(program).ok_or_else(|| Error::from_hresult(E_FAIL))?;
        let app = Object::start(&known.class)?;
        Self::take(program, app, begun(program, before, &running(program)))
    }

    /// Takes charge of a program that answers.
    fn take(program: Program, app: Object, begun: Begun) -> Result<Self> {
        let mut instance = Self {
            program,
            app,
            begun,
            back: None,
            left_open: Cell::new(0),
        };
        let macros = value::MACROS_AS_SET.into();
        instance.back = Some(match program {
            _ if begun.joined => (
                instance.app.get("DisplayAlerts")?,
                instance.app.get("AutomationSecurity")?,
            ),
            Program::Word => (value::WORD_ASKING.into(), macros),
            Program::Excel => (true.into(), macros),
            Program::PowerPoint => (value::POWERPOINT_ASKING.into(), macros),
        });
        instance.quieten()?;
        Ok(instance)
    }

    /// The process to end when the program hangs, if it is ours alone.
    pub fn process(&self) -> Option<u32> {
        self.begun.process
    }

    fn quieten(&self) -> Result<()> {
        // PowerPoint refuses to be hidden as a whole. A presentation is
        // opened without a window instead. And what the user has open is
        // never hidden.
        if self.program != Program::PowerPoint && !self.begun.joined {
            self.app.set("Visible", false)?;
        }
        match self.program {
            Program::Word => self.app.set("DisplayAlerts", value::WORD_SILENT)?,
            Program::Excel => self.app.set("DisplayAlerts", false)?,
            Program::PowerPoint => self.app.set("DisplayAlerts", value::POWERPOINT_SILENT)?,
        }
        self.app.set("AutomationSecurity", value::MACROS_OFF)
    }

    /// Writes the document at `source` as a PDF at `result`.
    pub fn to_pdf(&self, source: &Path, result: &Path) -> Result<()> {
        let result = text(result)?;
        let (method, arguments) = match self.program {
            Program::Word => (
                "ExportAsFixedFormat",
                vec![
                    ("OutputFileName", result),
                    ("ExportFormat", value::WORD_PDF.into()),
                    ("OpenAfterExport", false.into()),
                ],
            ),
            Program::Excel => (
                "ExportAsFixedFormat",
                vec![
                    ("Type", value::EXCEL_PDF.into()),
                    ("Filename", result),
                    ("OpenAfterPublish", false.into()),
                ],
            ),
            Program::PowerPoint => (
                "SaveAs",
                vec![
                    ("FileName", result),
                    ("FileFormat", value::POWERPOINT_PDF.into()),
                ],
            ),
        };
        self.write(source, method, arguments)
    }

    /// Writes the PDF at `source` as a Word document at `result`. Only
    /// Word can do this.
    pub fn pdf_to_word(&self, source: &Path, result: &Path) -> Result<()> {
        let arguments = vec![
            ("FileName", text(result)?),
            ("FileFormat", value::WORD_DOCUMENT.into()),
            ("AddToRecentFiles", false.into()),
        ];
        self.write(source, "SaveAs2", arguments)
    }

    /// Opens a document, has it write itself with this method, and
    /// closes it again however that went.
    fn write(&self, source: &Path, method: &str, arguments: Vec<(&str, VARIANT)>) -> Result<()> {
        let document = self.open(source)?;
        let written = document.call(method, arguments);
        self.close(&document);
        written.map(drop)
    }

    /// Opens a file read-only, without a window and without questions.
    fn open(&self, source: &Path) -> Result<Object> {
        let arguments = match self.program {
            Program::Word => vec![
                ("FileName", text(source)?),
                ("ConfirmConversions", false.into()),
                ("ReadOnly", true.into()),
                ("AddToRecentFiles", false.into()),
                ("PasswordDocument", NO_PASSWORD.into()),
                ("Revert", false.into()),
                ("Visible", false.into()),
                ("OpenAndRepair", false.into()),
                ("NoEncodingDialog", true.into()),
            ],
            Program::Excel => vec![
                ("Filename", text(source)?),
                // Zero: links to other files are neither followed nor
                // asked about.
                ("UpdateLinks", 0.into()),
                ("ReadOnly", true.into()),
                ("Password", NO_PASSWORD.into()),
                ("IgnoreReadOnlyRecommended", true.into()),
                ("AddToMru", false.into()),
            ],
            Program::PowerPoint => vec![
                ("FileName", text(source)?),
                ("ReadOnly", value::YES.into()),
                ("Untitled", value::NO.into()),
                ("WithWindow", value::NO.into()),
            ],
        };
        self.app
            .child(collection(self.program))?
            .call_for_object("Open", arguments)
    }

    /// Closes what was opened here, without saving.
    fn close(&self, document: &Object) {
        let arguments = match self.program {
            Program::Word => vec![("SaveChanges", value::WORD_DISCARD.into())],
            Program::Excel => vec![("SaveChanges", false.into())],
            Program::PowerPoint => Vec::new(),
        };
        if document.call("Close", arguments).is_err() {
            self.left_open.set(self.left_open.get() + 1);
        }
    }

    /// Whether the user has something open in this program.
    fn is_shared(&self) -> bool {
        if self.begun.joined {
            return true;
        }
        if self
            .begun
            .process
            .is_some_and(|process| is_used(self.program, process))
        {
            return true;
        }
        match self.open_count() {
            Some(open) => open > self.left_open.get(),
            // It does not answer. Only one that is surely ours is quit.
            None => self.begun.process.is_none(),
        }
    }

    /// How many documents the program has open.
    fn open_count(&self) -> Option<i32> {
        let open = self.app.child(collection(self.program)).ok()?;
        i32::try_from(&open.get("Count").ok()?).ok()
    }

    /// Leaves the program to the user, the way it would have been found.
    fn give_back(&self) {
        let Some((alerts, macros)) = &self.back else {
            return;
        };
        let _ = self.app.set("DisplayAlerts", alerts.clone());
        let _ = self.app.set("AutomationSecurity", macros.clone());
        if !self.begun.joined {
            let _ = self.app.set("Visible", true);
        }
    }

    fn quit(&self) {
        let arguments = match self.program {
            // Or Word may ask whether to keep changes to its template.
            Program::Word => vec![("SaveChanges", value::WORD_DISCARD.into())],
            Program::Excel | Program::PowerPoint => Vec::new(),
        };
        if self.app.call("Quit", arguments).is_ok() {
            return;
        }
        // Nobody sees this program, so one that does not listen would
        // stay for ever. It may also be on its way out already.
        let Some(process) = self.begun.process else {
            return;
        };
        let patience = Instant::now() + PROCESS_KILL_WAIT;
        while running(self.program).contains(&process) {
            if Instant::now() >= patience {
                end(self.program, process);
                return;
            }
            thread::sleep(OFFICE_POLL);
        }
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        if self.is_shared() {
            self.give_back();
        } else {
            self.quit();
        }
    }
}

/// A path as a value for Office.
fn text(path: &Path) -> Result<VARIANT> {
    let wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    Ok(BSTR::from_wide(&wide)?.into())
}
