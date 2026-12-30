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
fn a_new_process_of_word_or_excel_is_ours_to_end() {
    for program in [Program::Word, Program::Excel] {
        let ours = |process| Begun {
            process,
            joined: false,
        };
        assert_eq!(begun(program, &[], &[8]), ours(Some(8)));
        assert_eq!(begun(program, &[4, 12], &[4, 8, 12]), ours(Some(8)));
        // Two at once: there is no telling which one is whose.
        assert_eq!(begun(program, &[4], &[4, 8, 12]), ours(None));
        // None at all: whatever answered ran before.
        let joined = Begun {
            process: None,
            joined: true,
        };
        assert_eq!(begun(program, &[4], &[4]), joined);
        assert_eq!(begun(program, &[4], &[]), joined);
    }
}

#[test]
fn powerpoint_is_only_ours_when_none_ran_before() {
    let whose = |before: &[u32], now: &[u32]| {
        let begun = begun(Program::PowerPoint, before, now);
        assert_eq!(begun.joined, begun.process.is_none());
        begun.process
    };
    assert_eq!(whose(&[], &[8]), Some(8));
    // One of an earlier job was still on its way out.
    assert_eq!(whose(&[4], &[8]), Some(8));
    assert_eq!(whose(&[4], &[4]), None);
    // The second one hands its work to the first and goes away.
    assert_eq!(whose(&[4], &[4, 8]), None);
    assert_eq!(whose(&[], &[8, 12]), None);
}

#[test]
fn a_process_that_does_not_exist_is_not_ended() {
    assert!(!end(Program::Word, u32::MAX - 3));
}
