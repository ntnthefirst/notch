//! The user's own Office, driven without ever showing it.
//!
//! Word, Excel and PowerPoint are started through their automation
//! names, kept invisible, told to ask nothing and to run no macros, and
//! given one document at a time, opened read-only. Word and Excel start
//! a process of their own for this, which is quit again. PowerPoint only
//! ever runs once: when the user has it open it is joined, its own
//! presentations are left alone and it is not quit.

use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{E_FAIL, RPC_E_CALL_REJECTED, RPC_E_SERVERCALL_RETRYLATER};
use windows::Win32::System::Com::CLSIDFromProgID;
use windows::core::{BSTR, Error, GUID, HRESULT, HSTRING, Result, VARIANT};

use super::dispatch::Object;
use super::{process, registry_value};

#[cfg(test)]
mod tests;

/// A program of Office that can be driven.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Program {
    Word,
    Excel,
    PowerPoint,
}

impl Program {
    /// The name the program is registered under for automation.
    const fn name(self) -> &'static str {
        match self {
            Self::Word => "Word.Application",
            Self::Excel => "Excel.Application",
            Self::PowerPoint => "PowerPoint.Application",
        }
    }

    /// The collection of what the program has open.
    const fn open(self) -> &'static str {
        match self {
            Self::Word => "Documents",
            Self::Excel => "Workbooks",
            Self::PowerPoint => "Presentations",
        }
    }
}

/// Where a program is registered.
struct Registered {
    class: GUID,
    /// The file name of the program, such as `WINWORD.EXE`.
    image: String,
}

/// Whether the program is installed. This reads the registry and looks
/// for the file; nothing is started.
pub fn installed(program: Program) -> bool {
    registered(program).is_some()
}

fn registered(program: Program) -> Option<Registered> {
    // SAFETY: the name is a null-terminated string that outlives the call.
    let class = unsafe { CLSIDFromProgID(&HSTRING::from(program.name())) }.ok()?;
    let key = format!("CLSID\\{{{class:?}}}\\LocalServer32");
    // An Office of 32 bits may be registered among the 32-bit classes.
    let command = registry_value::read_class_text(&key, "")
        .or_else(|| registry_value::read_class_text(&format!("WOW6432Node\\{key}"), ""))?;
    let server = server(&command)?;
    let image = server.file_name()?.to_str()?.to_owned();
    server.is_file().then_some(Registered { class, image })
}

/// The program in a registered command line, which may be quoted and
/// may be followed by switches.
fn server(command: &str) -> Option<PathBuf> {
    let command = command.trim();
    let path = match command.strip_prefix('"') {
        Some(quoted) => quoted.split('"').next()?,
        None => {
            let end = command.to_ascii_lowercase().find(".exe")? + ".exe".len();
            command.get(..end)?
        }
    };
    (!path.is_empty()).then(|| PathBuf::from(path))
}

/// Ends the process of an instance that hangs. `process` must come from
/// [`Instance::process`]: nothing else is ever ended.
pub fn end(program: Program, process: u32) {
    if let Some(registered) = registered(program) {
        process::end(process, &registered.image);
    }
}

/// What kind of failure Office reported.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// Office is busy or shows a question, and takes no calls.
    Busy,
    /// The document needs a password.
    Protected,
    Other,
}

/// Tells the failures apart that the user can do something about.
pub fn trouble(error: &Error) -> Trouble {
    /// Excel, while it is busy or shows a question.
    const IGNORED: HRESULT = HRESULT(0x800a_c472_u32 as i32);
    /// Word, for a password that is wrong.
    const WRONG_PASSWORD: HRESULT = HRESULT(0x800a_1520_u32 as i32);
    let code = error.code();
    if [RPC_E_CALL_REJECTED, RPC_E_SERVERCALL_RETRYLATER, IGNORED].contains(&code) {
        Trouble::Busy
    } else if code == WRONG_PASSWORD {
        Trouble::Protected
    } else {
        Trouble::Other
    }
}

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
    /// `ppAlertsNone`.
    pub const POWERPOINT_SILENT: i32 = 1;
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

/// A running program of Office. Dropping it quits the program, unless
/// someone else has something open in it.
pub struct Instance {
    program: Program,
    app: Object,
    /// The process, when it is certain that it was started here.
    process: Option<u32>,
    /// The program ran already and is the user's.
    joined: bool,
    /// How to leave alerts and macros when the program stays open.
    back: (VARIANT, VARIANT),
}

impl Instance {
    /// Starts the program hidden and quiet. The calling thread must have
    /// entered COM and keeps the instance.
    pub fn start(program: Program) -> Result<Self> {
        let registered = registered(program).ok_or_else(|| Error::from_hresult(E_FAIL))?;
        let before = process::running(&registered.image);
        let app = Object::start(&registered.class)?;
        let mut new = process::running(&registered.image);
        new.retain(|id| !before.contains(id));
        // PowerPoint is one process for everyone who asks for it.
        let joined = program == Program::PowerPoint && !before.is_empty();
        // More than one new process: the user started one at the same
        // moment, and there is no telling which is whose.
        let process = match new[..] {
            [id] if !joined => Some(id),
            _ => None,
        };
        let back = match program {
            Program::Word => (value::WORD_ASKING.into(), value::MACROS_AS_SET.into()),
            Program::Excel => (true.into(), value::MACROS_AS_SET.into()),
            Program::PowerPoint => (app.get("DisplayAlerts")?, app.get("AutomationSecurity")?),
        };
        let instance = Self {
            program,
            app,
            process,
            joined,
            back,
        };
        instance.quieten()?;
        Ok(instance)
    }

    /// The process to end when the program hangs, if it is ours alone.
    pub fn process(&self) -> Option<u32> {
        self.process
    }

    fn quieten(&self) -> Result<()> {
        match self.program {
            Program::Word => {
                self.app.set("Visible", false)?;
                self.app.set("DisplayAlerts", value::WORD_SILENT)?;
            }
            Program::Excel => {
                self.app.set("Visible", false)?;
                self.app.set("DisplayAlerts", false)?;
            }
            // PowerPoint refuses to be hidden as a whole. A presentation
            // is opened without a window instead.
            Program::PowerPoint => self.app.set("DisplayAlerts", value::POWERPOINT_SILENT)?,
        }
        self.app.set("AutomationSecurity", value::MACROS_OFF)
    }

    /// Writes the document at `source` as a PDF at `result`.
    pub fn to_pdf(&self, source: &Path, result: &Path) -> Result<()> {
        let document = self.open(source)?;
        let written = match self.program {
            Program::Word => document.call(
                "ExportAsFixedFormat",
                vec![
                    ("OutputFileName", text(result)?),
                    ("ExportFormat", value::WORD_PDF.into()),
                    ("OpenAfterExport", false.into()),
                ],
            ),
            Program::Excel => document.call(
                "ExportAsFixedFormat",
                vec![
                    ("Type", value::EXCEL_PDF.into()),
                    ("Filename", text(result)?),
                    ("OpenAfterPublish", false.into()),
                ],
            ),
            Program::PowerPoint => document.call(
                "SaveAs",
                vec![
                    ("FileName", text(result)?),
                    ("FileFormat", value::POWERPOINT_PDF.into()),
                ],
            ),
        };
        self.close(&document);
        written.map(drop)
    }

    /// Writes the PDF at `source` as a Word document at `result`. Only
    /// Word can do this.
    pub fn pdf_to_word(&self, source: &Path, result: &Path) -> Result<()> {
        let document = self.open(source)?;
        let written = document.call(
            "SaveAs2",
            vec![
                ("FileName", text(result)?),
                ("FileFormat", value::WORD_DOCUMENT.into()),
                ("AddToRecentFiles", false.into()),
            ],
        );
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
            .child(self.program.open())?
            .call_for_object("Open", arguments)
    }

    /// Closes what was opened here, without saving. A failure is left:
    /// what is still open keeps the program from being quit below.
    fn close(&self, document: &Object) {
        let arguments = match self.program {
            Program::Word => vec![("SaveChanges", value::WORD_DISCARD.into())],
            Program::Excel => vec![("SaveChanges", false.into())],
            Program::PowerPoint => Vec::new(),
        };
        let _ = document.call("Close", arguments);
    }

    /// How many documents the program has open.
    fn open_count(&self) -> Option<i32> {
        let open = self.app.child(self.program.open()).ok()?;
        i32::try_from(&open.get("Count").ok()?).ok()
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        // Anything open now was opened by someone else: a document the
        // user double-clicked can land in a program that already runs.
        if !self.joined && self.open_count() == Some(0) {
            let _ = self.app.call("Quit", Vec::new());
            return;
        }
        // The program stays, as the user would have found it.
        let _ = self.app.set("DisplayAlerts", self.back.0.clone());
        let _ = self.app.set("AutomationSecurity", self.back.1.clone());
        if !self.joined {
            let _ = self.app.set("Visible", true);
        }
    }
}

/// A path as a value for Office.
fn text(path: &Path) -> Result<VARIANT> {
    let wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    Ok(BSTR::from_wide(&wide)?.into())
}
