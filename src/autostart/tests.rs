use std::path::Path;

use super::fake::FakeRunKey;
use super::*;

const HERE: &str = r"C:\Program Files\Notch\notch.exe";
const HERE_COMMAND: &str = r#""C:\Program Files\Notch\notch.exe""#;
const OTHER_NAME: &str = "OneDrive";
const OTHER_COMMAND: &str = r#""C:\Program Files\Microsoft OneDrive\OneDrive.exe" /background"#;
const ACCESS_DENIED: u32 = 5;

/// A list that already holds another program, and the app's view of it.
fn autostart() -> (FakeRunKey, Autostart) {
    let key = FakeRunKey::new();
    key.insert(OTHER_NAME, OTHER_COMMAND);
    let autostart = Autostart::new(Box::new(key.clone()), Path::new(HERE));
    (key, autostart)
}

#[test]
fn it_is_off_until_the_switch_is_flipped() {
    let (key, autostart) = autostart();
    assert_eq!(autostart.status(), Ok(Status::Off));
    assert!(!Status::Off.is_on());
    // Looking changes nothing.
    assert_eq!(key.changes(), 0);
    assert_eq!(key.names(), [OTHER_NAME]);
}

#[test]
fn switching_on_writes_one_value_under_our_name() {
    let (key, mut autostart) = autostart();
    assert_eq!(autostart.switch(true), Ok(()));

    assert_eq!(key.value(VALUE_NAME).as_deref(), Some(HERE_COMMAND));
    assert_eq!(key.changes(), 1);
    assert_eq!(autostart.status(), Ok(Status::On));
    assert!(Status::On.is_on());
}

#[test]
fn switching_off_removes_exactly_our_value() {
    let (key, mut autostart) = autostart();
    autostart.switch(true).unwrap();
    assert_eq!(autostart.switch(false), Ok(()));

    assert_eq!(key.names(), [OTHER_NAME]);
    assert_eq!(key.value(OTHER_NAME).as_deref(), Some(OTHER_COMMAND));
    assert_eq!(autostart.status(), Ok(Status::Off));
}

#[test]
fn values_of_other_programs_are_never_touched() {
    let (key, mut autostart) = autostart();
    for on in [true, true, false, false, true, false] {
        autostart.switch(on).unwrap();
        assert_eq!(key.value(OTHER_NAME).as_deref(), Some(OTHER_COMMAND));
    }
    assert_eq!(key.names(), [OTHER_NAME]);
}

#[test]
fn a_switch_that_is_already_there_writes_nothing() {
    let (key, mut autostart) = autostart();
    assert_eq!(autostart.switch(false), Ok(()));
    assert_eq!(key.changes(), 0);

    autostart.switch(true).unwrap();
    assert_eq!(autostart.switch(true), Ok(()));
    assert_eq!(key.changes(), 1);
}

#[test]
fn a_copy_in_another_place_counts_as_moved_and_is_pointed_here() {
    let (key, mut autostart) = autostart();
    key.insert(VALUE_NAME, r#""D:\Oud\Notch.exe""#);
    assert_eq!(autostart.status(), Ok(Status::Moved));
    assert!(Status::Moved.is_on());

    assert_eq!(autostart.switch(true), Ok(()));
    assert_eq!(key.value(VALUE_NAME).as_deref(), Some(HERE_COMMAND));
    assert_eq!(autostart.status(), Ok(Status::On));
}

#[test]
fn a_copy_in_another_place_is_ours_to_switch_off() {
    let (key, mut autostart) = autostart();
    key.insert(VALUE_NAME, r#""D:\Oud\Notch.exe""#);
    assert_eq!(autostart.switch(false), Ok(()));
    assert_eq!(key.value(VALUE_NAME), None);
}

#[test]
fn another_program_under_our_name_is_left_alone() {
    let (key, mut autostart) = autostart();
    let theirs = r#""C:\Tools\TopNotch\launcher.exe" --tray"#;
    key.insert(VALUE_NAME, theirs);
    assert_eq!(autostart.status(), Ok(Status::NameTaken));
    assert!(!Status::NameTaken.is_on());

    assert_eq!(autostart.switch(true), Err(AutostartError::NameTaken));
    assert_eq!(autostart.switch(false), Ok(()));

    assert_eq!(key.value(VALUE_NAME).as_deref(), Some(theirs));
    assert_eq!(key.changes(), 0);
}

#[test]
fn the_same_path_in_another_spelling_is_this_copy() {
    let (key, autostart) = autostart();
    key.insert(VALUE_NAME, r"c:\program files\notch\NOTCH.EXE");
    assert_eq!(autostart.status(), Ok(Status::On));
}

#[test]
fn a_refusal_by_windows_is_reported_and_changes_nothing() {
    let (key, mut autostart) = autostart();
    key.fail_with(Some(ACCESS_DENIED));
    let refused = AutostartError::Registry(ACCESS_DENIED);
    assert_eq!(autostart.status(), Err(refused));
    assert_eq!(autostart.switch(true), Err(refused));
    assert_eq!(autostart.switch(false), Err(refused));

    key.fail_with(None);
    assert_eq!(key.changes(), 0);
    assert_eq!(autostart.status(), Ok(Status::Off));
}

#[test]
fn the_errors_read_as_plain_sentences() {
    assert_eq!(
        AutostartError::Registry(ACCESS_DENIED).sentence(Lang::Nl),
        "Opstarten met Windows kon niet worden aangepast. (5)"
    );
    assert_eq!(
        AutostartError::NameTaken.sentence(Lang::En),
        "Another program already starts under the name Notch."
    );
}
