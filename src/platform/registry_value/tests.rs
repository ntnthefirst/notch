//! Reading is checked against the registry of the signed-in user. Writing
//! and removing are only ever called on a registry file of their own under
//! `target/`, which Windows keeps apart from the registry of the user and
//! of every other program: no test here can change a real setting.

use std::path::Path;

use windows::Win32::System::Registry::{KEY_ALL_ACCESS, RegLoadAppKeyW};

use super::*;
use crate::storage::testing::TestDir;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Values that Windows itself keeps for every signed-in user.
const SESSION_KEY: &str = "Volatile Environment";
const SESSION_TEXT: &str = "USERNAME";

/// The top of a private registry file. Its values are reached with an
/// empty key name.
pub(in crate::platform) struct PrivateHive(pub(in crate::platform) HKEY);

impl PrivateHive {
    pub(in crate::platform) fn load(file: &Path) -> Self {
        let file = HSTRING::from(file.as_os_str());
        let mut root = HKEY::default();
        // SAFETY: the file name is a null-terminated string that outlives
        // the call, and `root` is valid for the write.
        let loaded = unsafe { RegLoadAppKeyW(&file, &mut root, KEY_ALL_ACCESS.0, 0, 0) };
        assert_eq!(loaded, ERROR_SUCCESS);
        Self(root)
    }
}

impl Drop for PrivateHive {
    fn drop(&mut self) {
        // SAFETY: the handle came from RegLoadAppKeyW and is closed only
        // here, which also lets go of the file.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

fn unused_name(tag: &str) -> String {
    format!("Notch.UnitTest.{tag}.{}", std::process::id())
}

#[test]
fn a_value_that_is_not_there_reads_as_nothing() {
    assert_eq!(read_text(RUN_KEY, &unused_name("missing")), Ok(None));
    assert_eq!(read_number(RUN_KEY, &unused_name("missing")), None);
}

#[test]
fn a_key_that_is_not_there_reads_as_nothing() {
    let key = format!(r"Software\{}", unused_name("NoSuchKey"));
    assert_eq!(read_text(&key, "anything"), Ok(None));
    assert_eq!(read_number(&key, "anything"), None);
}

#[test]
fn text_that_windows_keeps_is_read() {
    let text = read_text(SESSION_KEY, SESSION_TEXT).unwrap();
    assert!(text.is_some_and(|text| !text.is_empty() && !text.contains('\0')));
}

#[test]
fn text_is_not_read_as_a_number() {
    assert_eq!(read_number(SESSION_KEY, SESSION_TEXT), None);
}

#[test]
fn removing_from_a_key_that_is_not_there_is_fine_and_creates_nothing() {
    let dir = TestDir::new("registry-no-key");
    let hive = PrivateHive::load(&dir.path().join("hive.dat"));

    assert_eq!(remove_value_in(hive.0, "NoSuchKey", "anything"), Ok(()));

    // Still not there: a write to it is refused, as below.
    assert_eq!(
        write_text_in(hive.0, "NoSuchKey", "anything", "text"),
        Err(ERROR_FILE_NOT_FOUND.0)
    );
}

#[test]
fn writing_needs_a_key_that_exists() {
    let dir = TestDir::new("registry-needs-key");
    let hive = PrivateHive::load(&dir.path().join("hive.dat"));

    // The call fails before anything is written: no key is ever created.
    assert_eq!(
        write_text_in(hive.0, "NoSuchKey", "anything", "text"),
        Err(ERROR_FILE_NOT_FOUND.0)
    );
    assert_eq!(read_text_in(hive.0, "NoSuchKey", "anything"), Ok(None));
}

#[test]
fn written_text_reads_back_and_can_be_replaced() {
    let dir = TestDir::new("registry-write");
    let hive = PrivateHive::load(&dir.path().join("hive.dat"));

    assert_eq!(
        write_text_in(hive.0, "", "Notch", r#""C:\Apps\notch.exe""#),
        Ok(())
    );
    assert_eq!(
        read_text_in(hive.0, "", "Notch"),
        Ok(Some(r#""C:\Apps\notch.exe""#.to_owned()))
    );

    assert_eq!(write_text_in(hive.0, "", "Notch", "korter"), Ok(()));
    assert_eq!(
        read_text_in(hive.0, "", "Notch"),
        Ok(Some("korter".to_owned()))
    );
}

#[test]
fn text_keeps_spaces_and_letters_beyond_ascii() {
    let dir = TestDir::new("registry-text");
    let hive = PrivateHive::load(&dir.path().join("hive.dat"));
    let text = r#""C:\Gebruikers\Zoë Müller\Eigen map\notch.exe""#;

    assert_eq!(write_text_in(hive.0, "", "Notch", text), Ok(()));
    assert_eq!(read_text_in(hive.0, "", "Notch"), Ok(Some(text.to_owned())));
}

#[test]
fn removing_one_value_leaves_the_others() {
    let dir = TestDir::new("registry-remove");
    let hive = PrivateHive::load(&dir.path().join("hive.dat"));
    assert_eq!(write_text_in(hive.0, "", "Notch", "ours"), Ok(()));
    assert_eq!(write_text_in(hive.0, "", "Other", "theirs"), Ok(()));

    assert_eq!(remove_value_in(hive.0, "", "Notch"), Ok(()));

    assert_eq!(read_text_in(hive.0, "", "Notch"), Ok(None));
    assert_eq!(
        read_text_in(hive.0, "", "Other"),
        Ok(Some("theirs".to_owned()))
    );
    // A second time there is nothing left to remove, which is fine.
    assert_eq!(remove_value_in(hive.0, "", "Notch"), Ok(()));
}

#[test]
fn an_empty_text_is_stored_as_an_empty_text() {
    let dir = TestDir::new("registry-empty");
    let hive = PrivateHive::load(&dir.path().join("hive.dat"));
    assert_eq!(write_text_in(hive.0, "", "Empty", ""), Ok(()));
    assert_eq!(read_text_in(hive.0, "", "Empty"), Ok(Some(String::new())));
    assert_eq!(read_number_in(hive.0, "", "Empty"), None);
}

#[test]
fn what_holds_for_the_whole_pc_can_be_read() {
    let build = read_machine_text(
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        "CurrentBuild",
    );
    assert!(build.is_some_and(|build| build.parse::<u32>().is_ok()));
    assert_eq!(
        read_machine_text(r"SOFTWARE\Notch\NoSuchKey", "Nothing"),
        None
    );

    // The scripting objects come with every Windows.
    let class = read_class_text(r"Scripting.Dictionary\CLSID", "");
    assert!(class.is_some_and(|class| class.starts_with('{') && class.ends_with('}')));
    assert_eq!(read_class_text(r"Notch.NoSuchClass\CLSID", ""), None);
}
