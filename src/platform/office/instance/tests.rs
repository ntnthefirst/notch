//! What Word, Excel and PowerPoint are told, and in which order, against
//! a program that is played by a script. No Office is started here.

use std::rc::Rc;

use windows::Win32::Foundation::{RPC_E_CALL_REJECTED, RPC_E_SERVERCALL_RETRYLATER};
use windows::core::HRESULT;

use super::played::{ALERTS_FOUND, MACROS_FOUND, Script};
use super::*;
use crate::platform::office::{Trouble, trouble};

/// A process id no process ever has, so nothing on this PC can be meant.
const NOBODY: u32 = u32::MAX - 3;

const OURS: Begun = Begun {
    process: Some(NOBODY),
    joined: false,
};
const OF_THE_USER: Begun = Begun {
    process: None,
    joined: true,
};

const SOURCE: &str = r"C:\room\copy-0\Mijn brief.docx";
const RESULT: &str = r"C:\room\0.pdf";
/// Word, for a password that is wrong.
const WRONG_PASSWORD: HRESULT = HRESULT(0x800a_1520_u32 as i32);

/// Has the played program make a PDF and lets go of it.
fn make_pdf(program: Program, script: &Rc<Script>, begun: Begun) -> Result<()> {
    let instance = Instance::take(program, script.app(), begun)?;
    instance.to_pdf(Path::new(SOURCE), Path::new(RESULT))
}

fn log_of(program: Program) -> Vec<String> {
    let script = Script::with_open(0);
    make_pdf(program, &script, OURS).unwrap();
    script.log()
}

#[test]
fn word_is_silenced_before_it_opens_anything_and_quits_without_saving() {
    assert_eq!(
        log_of(Program::Word),
        [
            "Visible = 0",
            "DisplayAlerts = 0",
            "AutomationSecurity = 3",
            &format!(
                "open.Open(FileName: {SOURCE}, ConfirmConversions: 0, ReadOnly: -1, \
                 AddToRecentFiles: 0, PasswordDocument: {NO_PASSWORD}, Revert: 0, Visible: 0, \
                 OpenAndRepair: 0, NoEncodingDialog: -1)"
            ),
            &format!(
                "document.ExportAsFixedFormat(OutputFileName: {RESULT}, ExportFormat: 17, \
                 OpenAfterExport: 0)"
            ),
            "document.Close(SaveChanges: 0)",
            "Quit(SaveChanges: 0)",
        ]
    );
}

#[test]
fn excel_is_silenced_before_it_opens_anything_and_quits_without_saving() {
    assert_eq!(
        log_of(Program::Excel),
        [
            "Visible = 0",
            "DisplayAlerts = 0",
            "AutomationSecurity = 3",
            &format!(
                "open.Open(Filename: {SOURCE}, UpdateLinks: 0, ReadOnly: -1, \
                 Password: {NO_PASSWORD}, IgnoreReadOnlyRecommended: -1, AddToMru: 0)"
            ),
            &format!(
                "document.ExportAsFixedFormat(Type: 0, Filename: {RESULT}, OpenAfterPublish: 0)"
            ),
            "document.Close(SaveChanges: 0)",
            "Quit()",
        ]
    );
}

#[test]
fn powerpoint_opens_a_presentation_without_a_window() {
    assert_eq!(
        log_of(Program::PowerPoint),
        [
            "DisplayAlerts = 1",
            "AutomationSecurity = 3",
            &format!("open.Open(FileName: {SOURCE}, ReadOnly: -1, Untitled: 0, WithWindow: 0)"),
            &format!("document.SaveAs(FileName: {RESULT}, FileFormat: 32)"),
            "document.Close()",
            "Quit()",
        ]
    );
}

#[test]
fn word_writes_a_pdf_as_a_document() {
    let script = Script::with_open(0);
    let word = Instance::take(Program::Word, script.app(), OURS).unwrap();
    let result = r"C:\room\0.docx";
    word.pdf_to_word(Path::new(SOURCE), Path::new(result))
        .unwrap();
    let written =
        format!("document.SaveAs2(FileName: {result}, FileFormat: 16, AddToRecentFiles: 0)");
    assert!(script.log().contains(&written), "{:?}", script.log());
}

#[test]
fn a_powerpoint_the_user_has_open_gets_its_settings_back_and_stays() {
    // Also when nothing is open in it: the user opened it for something.
    for open in [2, 0] {
        let script = Script::with_open(open);
        make_pdf(Program::PowerPoint, &script, OF_THE_USER).unwrap();
        let log = script.log();
        let end = [
            "document.Close()".to_owned(),
            format!("DisplayAlerts = {ALERTS_FOUND}"),
            format!("AutomationSecurity = {MACROS_FOUND}"),
        ];
        assert_eq!(log[log.len() - 3..], end);
        assert_eq!(script.open.get(), open);
    }
}

#[test]
fn a_word_that_is_the_users_is_neither_hidden_nor_shown_nor_quit() {
    let script = Script::with_open(1);
    make_pdf(Program::Word, &script, OF_THE_USER).unwrap();
    let touched = |line: &String| line.starts_with("Visible") || line.starts_with("Quit");
    assert!(!script.log().iter().any(touched), "{:?}", script.log());
}

#[test]
fn a_program_the_user_opened_something_in_is_shown_and_left() {
    let script = Script::with_open(0);
    let word = Instance::take(Program::Word, script.app(), OURS).unwrap();
    word.to_pdf(Path::new(SOURCE), Path::new(RESULT)).unwrap();
    // A document that was double-clicked landed in it.
    script.open.set(1);
    drop(word);
    let log = script.log();
    let end = [
        "DisplayAlerts = -1",
        "AutomationSecurity = 2",
        "Visible = -1",
    ];
    assert_eq!(log[log.len() - 3..], end);
}

#[test]
fn a_failed_export_closes_the_document_and_quits() {
    let failed = HRESULT(0x800a_03ec_u32 as i32);
    let script = Script::with_open(0).fail("ExportAsFixedFormat", failed, 1);
    let error = make_pdf(Program::Excel, &script, OURS).unwrap_err();
    assert_eq!(trouble(&error), Trouble::Other);
    let log = script.log();
    let end = ["document.Close(SaveChanges: 0)", "Quit()"];
    assert_eq!(log[log.len() - 2..], end);
}

#[test]
fn a_password_ends_the_work_before_anything_is_open() {
    let script = Script::with_open(0).fail("Open", WRONG_PASSWORD, 1);
    let error = make_pdf(Program::Word, &script, OURS).unwrap_err();
    assert_eq!(trouble(&error), Trouble::Protected);
    assert_eq!(script.log().last().unwrap(), "Quit(SaveChanges: 0)");
}

#[test]
fn a_document_that_will_not_close_does_not_keep_the_program() {
    let script = Script::with_open(0).fail("Close", HRESULT(-1), 1);
    make_pdf(Program::Word, &script, OURS).unwrap();
    assert_eq!(script.open.get(), 1);
    assert_eq!(script.log().last().unwrap(), "Quit(SaveChanges: 0)");
}

#[test]
fn a_program_that_is_busy_for_a_moment_is_asked_again() {
    let script = Script::with_open(0)
        .fail("Visible", RPC_E_CALL_REJECTED, 1)
        .fail("Open", RPC_E_SERVERCALL_RETRYLATER, 2);
    make_pdf(Program::Word, &script, OURS).unwrap();
    assert_eq!(script.log(), log_of(Program::Word));
}

#[test]
fn a_program_that_cannot_be_silenced_opens_nothing() {
    let script = Script::with_open(0).fail("AutomationSecurity", HRESULT(-1), 1);
    assert!(make_pdf(Program::Word, &script, OURS).is_err());
    assert_eq!(
        script.log(),
        ["Visible = 0", "DisplayAlerts = 0", "Quit(SaveChanges: 0)"]
    );
}

#[test]
fn a_program_that_does_not_answer_is_only_told_to_quit_when_it_is_ours() {
    let deaf = |begun: Begun| {
        let script = Script::with_open(0).fail("Count", HRESULT(-1), 1);
        make_pdf(Program::Excel, &script, begun).unwrap();
        script.log().last().unwrap().clone()
    };
    assert_eq!(deaf(OURS), "Quit()");
    let unknown = Begun {
        process: None,
        joined: false,
    };
    assert_eq!(deaf(unknown), "Visible = -1");
}

#[test]
fn a_path_becomes_text_for_office_unchanged() {
    let path = Path::new(r"C:\Mijn documenten\één brief.docx");
    assert_eq!(text(path).unwrap().to_string(), path.to_str().unwrap());
}
