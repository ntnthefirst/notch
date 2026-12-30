//! Only what can be checked without Office: nothing here starts it, and
//! whether it is installed on this PC is asked but not judged.

use super::*;

#[test]
fn the_program_is_taken_from_a_registered_command() {
    let quoted = r#""C:\Program Files\Microsoft Office\Root\Office16\WINWORD.EXE" /Automation"#;
    assert_eq!(
        server(quoted),
        Some(PathBuf::from(
            r"C:\Program Files\Microsoft Office\Root\Office16\WINWORD.EXE"
        ))
    );
    let plain = r"C:\PROGRA~1\MICROS~1\Office14\EXCEL.EXE /automation";
    assert_eq!(
        server(plain),
        Some(PathBuf::from(r"C:\PROGRA~1\MICROS~1\Office14\EXCEL.EXE"))
    );
    let bare = r"C:\Office\POWERPNT.exe";
    assert_eq!(server(bare), Some(PathBuf::from(bare)));
    assert_eq!(server(""), None);
    assert_eq!(server("\"\""), None);
    assert_eq!(server("no program here"), None);
}

#[test]
fn asking_whether_office_is_installed_starts_nothing() {
    // Whatever the answer on this PC, it comes from the registry alone.
    for program in [Program::Word, Program::Excel, Program::PowerPoint] {
        let found = installed(program);
        assert_eq!(found, registered(program).is_some());
        if let Some(registered) = registered(program) {
            assert!(registered.image.to_lowercase().ends_with(".exe"));
        }
    }
}

#[test]
fn failures_the_user_can_act_on_are_told_apart() {
    let error = |code: u32| Error::from_hresult(HRESULT(code as i32));
    assert_eq!(trouble(&error(0x8001_0001)), Trouble::Busy);
    assert_eq!(trouble(&error(0x8001_010a)), Trouble::Busy);
    assert_eq!(trouble(&error(0x800a_c472)), Trouble::Busy);
    assert_eq!(trouble(&error(0x800a_1520)), Trouble::Protected);
    assert_eq!(trouble(&error(0x800a_03ec)), Trouble::Other);
    assert_eq!(trouble(&error(0x8007_06ba)), Trouble::Other);
}

#[test]
fn a_path_becomes_text_for_office_unchanged() {
    let path = Path::new(r"C:\Mijn documenten\één brief.docx");
    assert_eq!(text(path).unwrap().to_string(), path.to_str().unwrap());
}
