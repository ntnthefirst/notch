use std::fs;
use std::path::PathBuf;

use super::*;
use crate::storage::testing::TestDir;
use crate::widgets::local::checklist;
use crate::widgets::parse::Reason;

fn text(id: &str, title: &str) -> String {
    format!(r#"{{"id":"{id}","title":"{title}","elements":[{{"type":"text","text":"x"}}]}}"#)
}

fn folder(dir: &DataDir) -> PathBuf {
    dir.root().join(FOLDER)
}

fn ids(listing: &Listing) -> Vec<&str> {
    listing
        .widgets
        .iter()
        .map(|widget| widget.id.as_str())
        .collect()
}

fn title(widget: &Widget) -> String {
    widget.title.render(None, Lang::En).text
}

#[test]
fn a_widget_is_saved_under_its_id_and_listed() {
    let test = TestDir::new("widgets-set");
    let dir = test.data_dir();
    assert_eq!(list(&dir, Lang::En), Listing::default());

    let saved = set(&dir, &text("weather", "Weather"), Lang::En).unwrap();
    assert_eq!(saved.id.as_str(), "weather");
    set(&dir, &text("a-list", "List"), Lang::En).unwrap();
    assert_eq!(
        TestDir::names_in(&folder(&dir)),
        ["a-list.json", "weather.json"]
    );
    // The file holds exactly what was given.
    assert_eq!(
        fs::read_to_string(folder(&dir).join("weather.json")).unwrap(),
        text("weather", "Weather")
    );

    let listing = list(&dir, Lang::En);
    assert_eq!(ids(&listing), ["a-list", "weather"]);
    assert!(listing.skipped.is_empty());
    assert_eq!(listing.widgets[1], saved);
}

#[test]
fn setting_the_same_id_again_replaces_the_widget() {
    let test = TestDir::new("widgets-replace");
    let dir = test.data_dir();
    set(&dir, &text("note", "First"), Lang::En).unwrap();
    set(&dir, &text("note", "Second"), Lang::En).unwrap();
    let listing = list(&dir, Lang::En);
    assert_eq!(ids(&listing), ["note"]);
    assert_eq!(title(&listing.widgets[0]), "Second");
    assert_eq!(TestDir::names_in(&folder(&dir)), ["note.json"]);
}

#[test]
fn an_invalid_widget_is_not_written() {
    let test = TestDir::new("widgets-invalid");
    let dir = test.data_dir();
    set(&dir, &text("note", "Kept"), Lang::En).unwrap();

    let cases = [
        "not json".to_owned(),
        text("note", ""),
        text("../note", "x"),
        r#"{"id":"note","title":"x","elements":[{"type":"button","label":"x","open":"http://example.com/"}]}"#.to_owned(),
        " ".repeat(FILE_MAX_BYTES + 1),
    ];
    for case in cases {
        let error = set(&dir, &case, Lang::En).unwrap_err();
        assert!(matches!(error, StoreError::Invalid(_)), "{error:?}");
        assert!(!error.sentence(Lang::Nl).is_empty());
    }
    let listing = list(&dir, Lang::En);
    assert_eq!(title(&listing.widgets[0]), "Kept");
    assert_eq!(TestDir::names_in(&folder(&dir)), ["note.json"]);
}

#[test]
fn an_id_can_never_name_a_file_outside_the_folder() {
    let test = TestDir::new("widgets-traversal");
    let dir = test.data_dir();
    fs::create_dir_all(dir.root()).unwrap();
    fs::write(dir.root().join("settings.json"), "mine").unwrap();
    fs::write(test.path().join("outside.json"), "mine").unwrap();

    let hostile = [
        "../settings",
        "..\\\\settings",
        "../../outside",
        "..",
        "sub/inner",
        "C:\\\\outside",
        "/outside",
        "settings.json",
        "nul",
        "con",
        "a:b",
    ];
    for id in hostile {
        let error = set(&dir, &text(id, "x"), Lang::En).unwrap_err();
        assert!(
            matches!(&error, StoreError::Invalid(problem) if problem.reason == Reason::BadId),
            "{id}: {error:?}"
        );
        let unescaped = id.replace("\\\\", "\\");
        assert_eq!(remove(&dir, &unescaped), Err(StoreError::NotFound), "{id}");
    }
    assert_eq!(
        fs::read_to_string(dir.root().join("settings.json")).unwrap(),
        "mine"
    );
    assert_eq!(
        fs::read_to_string(test.path().join("outside.json")).unwrap(),
        "mine"
    );
    assert!(!folder(&dir).exists());
    assert_eq!(test.file_names(), ["data", "outside.json"]);
    assert_eq!(TestDir::names_in(dir.root()), ["settings.json"]);
}

#[test]
fn a_widget_is_removed_with_its_ticks() {
    let test = TestDir::new("widgets-remove");
    let dir = test.data_dir();
    let checklist_text = r#"{"id":"todo","title":"T","source":{"type":"checklist"},
        "elements":[{"type":"list","items":[{"label":"a","check":"a"}]}]}"#;
    let widget = set(&dir, checklist_text, Lang::En).unwrap();
    checklist::toggle(&dir, &widget, "a").unwrap();
    set(&dir, &text("other", "Other"), Lang::En).unwrap();
    assert_eq!(
        TestDir::names_in(&folder(&dir)),
        ["other.json", "todo.json", "todo.state.json"]
    );

    assert_eq!(remove(&dir, "todo"), Ok(()));
    assert_eq!(TestDir::names_in(&folder(&dir)), ["other.json"]);
    assert_eq!(ids(&list(&dir, Lang::En)), ["other"]);

    assert_eq!(remove(&dir, "todo"), Err(StoreError::NotFound));
    assert_eq!(remove(&dir, "never-there"), Err(StoreError::NotFound));
    assert_eq!(remove(&dir, ""), Err(StoreError::NotFound));
    assert_eq!(TestDir::names_in(&folder(&dir)), ["other.json"]);
}

#[test]
fn removing_never_touches_a_folder() {
    let test = TestDir::new("widgets-remove-folder");
    let dir = test.data_dir();
    fs::create_dir_all(folder(&dir).join("album.json")).unwrap();
    fs::write(folder(&dir).join("album.json").join("keep.txt"), "mine").unwrap();
    assert_eq!(remove(&dir, "album"), Err(StoreError::NotFound));
    assert!(folder(&dir).join("album.json").join("keep.txt").exists());
}

#[test]
fn files_that_are_not_valid_widgets_are_skipped_with_a_reason() {
    let test = TestDir::new("widgets-skip");
    let dir = test.data_dir();
    set(&dir, &text("good", "Good"), Lang::En).unwrap();
    let widgets = folder(&dir);
    fs::write(widgets.join("broken.json"), "{").unwrap();
    fs::write(widgets.join("wrong.json"), text("wrong", "")).unwrap();
    fs::write(widgets.join("other.json"), text("another", "x")).unwrap();
    fs::write(widgets.join("Bad Name.json"), text("bad", "x")).unwrap();
    fs::write(widgets.join("big.json"), " ".repeat(FILE_MAX_BYTES + 1)).unwrap();
    fs::write(widgets.join("bytes.json"), [0xff, 0xfe, 0x00]).unwrap();
    fs::create_dir(widgets.join("folder.json")).unwrap();

    let listing = list(&dir, Lang::En);
    assert_eq!(ids(&listing), ["good"]);
    let reasons: Vec<(&str, &SkipReason)> = listing
        .skipped
        .iter()
        .map(|skipped| (skipped.file.as_str(), &skipped.reason))
        .collect();
    assert_eq!(reasons.len(), 7);
    assert_eq!(reasons[0], ("Bad Name.json", &SkipReason::BadFileName));
    assert_eq!(reasons[1], ("big.json", &SkipReason::TooLarge));
    assert!(matches!(
        reasons[2],
        ("broken.json", SkipReason::Invalid(_))
    ));
    assert_eq!(reasons[3], ("bytes.json", &SkipReason::Unreadable));
    assert_eq!(reasons[4], ("folder.json", &SkipReason::Unreadable));
    assert_eq!(reasons[5], ("other.json", &SkipReason::IdMismatch));
    assert!(
        matches!(reasons[6], ("wrong.json", SkipReason::Invalid(problem)) if problem.path == "title")
    );
    for skipped in &listing.skipped {
        for lang in Lang::ALL {
            let sentence = skipped.sentence(lang);
            assert!(sentence.starts_with(&skipped.file), "{sentence}");
            assert!(sentence.chars().count() < 160, "{sentence}");
        }
    }
    assert_eq!(
        listing.skipped[5].sentence(Lang::En),
        "other.json: The id does not match the file name."
    );
    // Skipped files are left exactly as they were.
    assert_eq!(
        fs::read_to_string(widgets.join("broken.json")).unwrap(),
        "{"
    );
    assert_eq!(TestDir::names_in(&widgets).len(), 8);
}

#[test]
fn files_that_are_not_widget_files_are_passed_over() {
    let test = TestDir::new("widgets-other-files");
    let dir = test.data_dir();
    set(&dir, &text("good", "Good"), Lang::En).unwrap();
    let widgets = folder(&dir);
    for name in [
        "good.state.json",
        "good.json.bad-1",
        "notes.txt",
        "good.json.tmp",
        "README",
        "x.JSON",
    ] {
        fs::write(widgets.join(name), "anything").unwrap();
    }
    let listing = list(&dir, Lang::En);
    assert_eq!(ids(&listing), ["good"]);
    assert!(listing.skipped.is_empty(), "{:?}", listing.skipped);
}

#[test]
fn the_folder_holds_only_so_many_widgets() {
    let test = TestDir::new("widgets-full");
    let dir = test.data_dir();
    for number in 0..WIDGETS_MAX {
        set(&dir, &text(&format!("w{number:02}"), "x"), Lang::En).unwrap();
    }
    assert_eq!(
        set(&dir, &text("one-more", "x"), Lang::En),
        Err(StoreError::Full)
    );
    // Replacing one that is there still works.
    assert!(set(&dir, &text("w00", "Changed"), Lang::En).is_ok());
    assert_eq!(list(&dir, Lang::En).widgets.len(), WIDGETS_MAX);

    // A file dropped in by hand does not push a widget out of the list.
    fs::write(folder(&dir).join("zz-extra.json"), text("zz-extra", "x")).unwrap();
    let listing = list(&dir, Lang::En);
    assert_eq!(listing.widgets.len(), WIDGETS_MAX);
    assert_eq!(listing.skipped.len(), 1);
    assert_eq!(listing.skipped[0].reason, SkipReason::Full);
    assert_eq!(listing.skipped[0].file, "zz-extra.json");

    // Every file that claims to be a widget counts towards the limit.
    assert_eq!(remove(&dir, "w01"), Ok(()));
    assert_eq!(
        set(&dir, &text("one-more", "x"), Lang::En),
        Err(StoreError::Full)
    );
    assert_eq!(remove(&dir, "zz-extra"), Ok(()));
    assert!(set(&dir, &text("one-more", "x"), Lang::En).is_ok());
}

#[test]
fn a_strange_file_name_is_made_fit_to_show() {
    let shown = skipped("a\u{202e}b\u{7}.json", SkipReason::BadFileName);
    assert_eq!(shown.file, "a?b?.json");
    let long = format!("{}.json", "n".repeat(200));
    assert_eq!(
        skipped(&long, SkipReason::BadFileName).file.chars().count(),
        SHOWN_NAME_CHARS
    );
}

#[test]
fn every_error_is_a_short_sentence_in_both_languages() {
    let errors = [
        StoreError::Full,
        StoreError::NotFound,
        StoreError::NotSaved,
        StoreError::NotRemoved,
    ];
    for lang in Lang::ALL {
        let mut seen = Vec::new();
        for error in &errors {
            let sentence = error.sentence(lang);
            assert!(sentence.ends_with('.'), "{sentence}");
            assert!(!seen.contains(&sentence));
            seen.push(sentence);
        }
    }
    let test = TestDir::new("widgets-sentence");
    let invalid = set(&test.data_dir(), &text("w", ""), Lang::Nl).unwrap_err();
    assert_eq!(invalid.sentence(Lang::Nl), "title: mag niet leeg zijn");
}
