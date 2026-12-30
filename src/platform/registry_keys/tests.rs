//! Looking is checked against the registry of the signed-in user. Making
//! and removing keys are only ever called on a registry file of their own
//! under `target/`, which Windows keeps apart from the registry of the
//! user and of every other program: no test here can change a real
//! setting.

use windows::Win32::System::Registry::{KEY_SET_VALUE, REG_DWORD, RegSetValueExW};

use super::super::registry_value::tests::PrivateHive;
use super::super::registry_value::write_text_in;
use super::*;
use crate::storage::testing::TestDir;

fn hive(label: &str) -> (TestDir, PrivateHive) {
    let dir = TestDir::new(label);
    let hive = PrivateHive::load(&dir.path().join("hive.dat"));
    (dir, hive)
}

fn text(name: &str, text: &str) -> (String, Option<String>) {
    (name.to_owned(), Some(text.to_owned()))
}

/// Stores a number, which is not text, in a value of the private file.
fn write_number(root: HKEY, key: &str, name: &str, number: u32) {
    let opened = Opened::open(root, key, KEY_SET_VALUE).unwrap();
    let name = HSTRING::from(name);
    // SAFETY: the key is open until `opened` is dropped, and the name is
    // a null-terminated string that outlives the call.
    let written =
        unsafe { RegSetValueExW(opened.0, &name, 0, REG_DWORD, Some(&number.to_le_bytes())) };
    assert_eq!(written, ERROR_SUCCESS);
}

#[test]
fn a_key_of_the_user_shows_what_it_holds() {
    let contents = look(r"Software\Microsoft\Windows\CurrentVersion")
        .unwrap()
        .unwrap();
    assert!(
        contents
            .subkeys
            .iter()
            .any(|name| name.eq_ignore_ascii_case("Explorer"))
    );
    assert!(contents.subkeys.iter().all(|name| !name.is_empty()));
}

#[test]
fn a_key_that_is_not_there_is_nothing_to_look_at() {
    let key = format!(r"Software\Notch.UnitTest.NoSuchKey.{}", std::process::id());
    assert_eq!(look(&key), Ok(None));
}

#[test]
fn a_new_key_is_empty_and_making_it_again_changes_nothing() {
    let (_dir, hive) = hive("keys-create");

    assert_eq!(create_in(hive.0, "Notch.Keep"), Ok(true));
    assert_eq!(look_in(hive.0, "Notch.Keep"), Ok(Some(Contents::default())));

    assert_eq!(write_text_in(hive.0, "Notch.Keep", "", "Bewaren"), Ok(()));
    assert_eq!(create_in(hive.0, "Notch.Keep"), Ok(false));
    assert_eq!(
        look_in(hive.0, "Notch.Keep").unwrap().unwrap().values,
        [text("", "Bewaren")]
    );
}

#[test]
fn a_key_is_made_one_level_at_a_time() {
    let (_dir, hive) = hive("keys-levels");

    // Nothing is made on the way to a key whose parent is missing.
    assert_eq!(
        create_in(hive.0, r"*\shell\Notch.Keep"),
        Err(ERROR_FILE_NOT_FOUND.0)
    );
    assert_eq!(look_in(hive.0, "*"), Ok(None));

    assert_eq!(create_in(hive.0, "*"), Ok(true));
    assert_eq!(create_in(hive.0, r"*\shell"), Ok(true));
    assert_eq!(create_in(hive.0, r"*\shell\Notch.Keep"), Ok(true));
    assert_eq!(
        look_in(hive.0, "*").unwrap().unwrap().subkeys,
        ["shell".to_owned()]
    );
    assert_eq!(
        look_in(hive.0, r"*\shell").unwrap().unwrap().subkeys,
        ["Notch.Keep".to_owned()]
    );
}

#[test]
fn a_name_that_ends_in_nothing_is_no_key() {
    let (_dir, hive) = hive("keys-bad-name");
    assert_eq!(create_in(hive.0, ""), Err(ERROR_BAD_PATHNAME.0));
    assert_eq!(create_in(hive.0, r"a\"), Err(ERROR_BAD_PATHNAME.0));
    assert_eq!(look_in(hive.0, "a"), Ok(None));
}

#[test]
fn looking_lists_text_other_values_and_the_keys_below() {
    let (_dir, hive) = hive("keys-look");
    assert_eq!(create_in(hive.0, "Map met spaties"), Ok(true));
    let key = "Map met spaties";
    let command = "\"C:\\Gebruikers\\Zo\u{eb}\\notch.exe\" --keep \"%1\"";
    assert_eq!(write_text_in(hive.0, key, "", command), Ok(()));
    assert_eq!(write_text_in(hive.0, key, "Icon", ""), Ok(()));
    write_number(hive.0, key, "Getal", 7);
    assert_eq!(create_in(hive.0, r"Map met spaties\command"), Ok(true));
    assert_eq!(create_in(hive.0, r"Map met spaties\ander"), Ok(true));

    let mut contents = look_in(hive.0, key).unwrap().unwrap();
    contents.values.sort();
    contents.subkeys.sort();
    assert_eq!(
        contents.values,
        [
            text("", command),
            ("Getal".to_owned(), None),
            text("Icon", "")
        ]
    );
    assert_eq!(contents.subkeys, ["ander".to_owned(), "command".to_owned()]);
}

#[test]
fn only_a_key_that_holds_nothing_is_removed() {
    let (_dir, hive) = hive("keys-remove");
    assert_eq!(create_in(hive.0, "Ours"), Ok(true));
    assert_eq!(create_in(hive.0, r"Ours\command"), Ok(true));
    assert_eq!(write_text_in(hive.0, r"Ours\command", "", "x"), Ok(()));

    // A key below it, or a value in it, keeps a key where it is.
    assert_eq!(remove_empty_in(hive.0, "Ours"), Err(ERROR_DIR_NOT_EMPTY.0));
    assert_eq!(
        remove_empty_in(hive.0, r"Ours\command"),
        Err(ERROR_DIR_NOT_EMPTY.0)
    );
    assert!(look_in(hive.0, r"Ours\command").unwrap().is_some());

    assert_eq!(
        registry_value::remove_value_in(hive.0, r"Ours\command", ""),
        Ok(())
    );
    assert_eq!(remove_empty_in(hive.0, r"Ours\command"), Ok(()));
    assert_eq!(look_in(hive.0, r"Ours\command"), Ok(None));
    assert_eq!(remove_empty_in(hive.0, "Ours"), Ok(()));
    assert_eq!(look_in(hive.0, "Ours"), Ok(None));

    // A second time there is nothing left to remove, which is fine.
    assert_eq!(remove_empty_in(hive.0, "Ours"), Ok(()));
}

#[test]
fn removing_one_key_leaves_the_keys_beside_it() {
    let (_dir, hive) = hive("keys-beside");
    assert_eq!(create_in(hive.0, "shell"), Ok(true));
    assert_eq!(create_in(hive.0, r"shell\Ours"), Ok(true));
    assert_eq!(create_in(hive.0, r"shell\Theirs"), Ok(true));
    assert_eq!(write_text_in(hive.0, r"shell\Theirs", "", "x"), Ok(()));

    assert_eq!(remove_empty_in(hive.0, r"shell\Ours"), Ok(()));

    let left = look_in(hive.0, "shell").unwrap().unwrap();
    assert_eq!(left.subkeys, ["Theirs".to_owned()]);
    assert_eq!(
        look_in(hive.0, r"shell\Theirs").unwrap().unwrap().values,
        [text("", "x")]
    );
}
