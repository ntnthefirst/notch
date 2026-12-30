use std::fs;

use super::*;
use crate::settings::appearance::Surface;
use crate::settings::general::Mode;
use crate::settings::pages::Page;
use crate::storage::testing::TestDir;

fn files(dir: &TestDir) -> Vec<String> {
    TestDir::names_in(dir.data_dir().root())
}

fn text_on_disk(dir: &TestDir) -> String {
    let bytes = dir.data_dir().read(FILE_NAME).unwrap().unwrap();
    String::from_utf8(bytes).unwrap()
}

#[test]
fn without_a_file_the_defaults_load_and_nothing_is_written() {
    let dir = TestDir::new("settings-first-run");
    let loaded = load(&dir.data_dir());
    assert_eq!(loaded.value, Document::default());
    assert_eq!(loaded.note, None);
    assert!(!dir.data_dir().root().exists());
}

#[test]
fn saved_settings_load_again() {
    let dir = TestDir::new("settings-roundtrip");
    let data = dir.data_dir();
    let mut document = load(&data).value;
    let mut chosen = document.settings().clone();
    chosen.general.mode = Mode::AlwaysVisible;
    chosen.appearance.surface = Surface::Solid;
    chosen.pages.set_enabled(Page::Calls, false);
    document.set(chosen.clone());
    save(&data, &document).unwrap();

    let loaded = load(&data);
    assert_eq!(loaded.note, None);
    assert_eq!(loaded.value.settings(), &chosen);
    assert_eq!(text_on_disk(&dir), document.to_text());
    assert_eq!(files(&dir), [FILE_NAME]);
}

#[test]
fn saving_keeps_what_the_file_held_beyond_the_settings() {
    let dir = TestDir::new("settings-unknown-keys");
    let data = dir.data_dir();
    let by_hand = r#"{
  "mine": {"keep": [1, 2, 3]},
  "general": {"mode": "always_visible", "mine too": true}
}"#;
    data.write(FILE_NAME, by_hand.as_bytes()).unwrap();

    let mut document = load(&data).value;
    let mut chosen = document.settings().clone();
    assert_eq!(chosen.general.mode, Mode::AlwaysVisible);
    chosen.general.start_with_windows = true;
    document.set(chosen);
    save(&data, &document).unwrap();

    let text = text_on_disk(&dir);
    assert!(text.starts_with(
        "{\n  \"mine\": {\n    \"keep\": [\n      1,\n      2,\n      3\n    ]\n  },\n"
    ));
    assert!(text.contains("    \"mode\": \"always_visible\",\n    \"mine too\": true,\n"));
    assert!(text.contains("    \"start_with_windows\": true,\n    \"explorer_menu\": false,\n"));
    assert!(text.ends_with("}\n"));
    assert_eq!(load(&data).value, document);
}

#[test]
fn a_damaged_file_gives_the_defaults_a_copy_and_a_note() {
    let dir = TestDir::new("settings-damaged");
    let data = dir.data_dir();
    let damaged = "{\"general\": {\"mode\": \"always_visible\",}}";
    data.write(FILE_NAME, damaged.as_bytes()).unwrap();

    let loaded = load(&data);
    assert_eq!(loaded.value, Document::default());
    let kept_as = Some("settings.json.bad-1".to_owned());
    assert_eq!(loaded.note, Some(Note::Damaged { kept_as }));
    assert_eq!(files(&dir), ["settings.json", "settings.json.bad-1"]);
    let copy = fs::read(data.root().join("settings.json.bad-1")).unwrap();
    assert_eq!(copy, damaged.as_bytes());
    assert_eq!(text_on_disk(&dir), damaged);
}

#[test]
fn valid_json_that_is_no_object_counts_as_damaged_too() {
    let dir = TestDir::new("settings-not-an-object");
    let data = dir.data_dir();
    data.write(FILE_NAME, b"[\"always_visible\"]").unwrap();
    let loaded = load(&data);
    assert_eq!(loaded.value, Document::default());
    assert!(matches!(
        loaded.note,
        Some(Note::Damaged { kept_as: Some(_) })
    ));
}

#[test]
fn saving_after_damage_replaces_the_file_and_leaves_the_copy() {
    let dir = TestDir::new("settings-repair");
    let data = dir.data_dir();
    data.write(FILE_NAME, b"not json at all").unwrap();
    let loaded = load(&data);
    save(&data, &loaded.value).unwrap();

    let again = load(&data);
    assert_eq!(again.note, None);
    assert_eq!(again.value, Document::default());
    assert_eq!(files(&dir), ["settings.json", "settings.json.bad-1"]);
    let copy = fs::read(data.root().join("settings.json.bad-1")).unwrap();
    assert_eq!(copy, b"not json at all");
}

#[test]
fn a_file_that_cannot_be_read_gives_the_defaults_and_says_so() {
    let dir = TestDir::new("settings-unreadable");
    let data = dir.data_dir();
    fs::create_dir_all(data.root().join(FILE_NAME)).unwrap();

    let loaded = load(&data);
    assert_eq!(loaded.value, Document::default());
    assert!(matches!(loaded.note, Some(Note::Unreadable(_))));
    // Saving cannot work either, and says so instead of removing anything.
    assert!(save(&data, &loaded.value).is_err());
    assert!(data.root().join(FILE_NAME).is_dir());
}

#[test]
fn notes_read_as_sentences_in_both_languages() {
    let kept = Note::Damaged {
        kept_as: Some("settings.json.bad-2".to_owned()),
    };
    assert_eq!(
        note_sentence(&kept, Lang::Nl),
        "Je instellingen waren beschadigd. Notch gebruikt weer de standaard. \
         Het oude bestand is bewaard als: settings.json.bad-2"
    );
    assert_eq!(
        note_sentence(&kept, Lang::En),
        "Your settings were damaged. Notch is back on the defaults. \
         The old file was kept as: settings.json.bad-2"
    );

    let lost = Note::Damaged { kept_as: None };
    assert_eq!(
        note_sentence(&lost, Lang::Nl),
        "Je instellingen waren beschadigd. Notch gebruikt weer de standaard."
    );

    let unreadable = Note::Unreadable(StorageError::TooLarge(FILE_NAME.to_owned()));
    assert_eq!(
        note_sentence(&unreadable, Lang::En),
        "Your settings could not be read. Notch uses the defaults for now."
    );
    assert_eq!(
        save_failed_sentence(Lang::Nl),
        "Je instellingen konden niet opgeslagen worden."
    );
    assert_eq!(
        save_failed_sentence(Lang::En),
        "Your settings could not be saved."
    );
}
