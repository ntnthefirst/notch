use std::fs;

use super::*;
use crate::shelf::model::Facts;
use crate::storage::testing::TestDir;

const FILE: Option<Facts> = Some(Facts {
    folder: false,
    size: Some(3),
});

fn shelf_of(paths: &[&str], now_ms: u64) -> Shelf {
    let mut shelf = Shelf::default();
    shelf.keep(paths.iter().map(|path| (PathBuf::from(path), FILE)), now_ms);
    shelf
}

fn files(dir: &TestDir) -> Vec<String> {
    TestDir::names_in(dir.data_dir().root())
}

fn text_on_disk(dir: &TestDir) -> String {
    let bytes = dir.data_dir().read(FILE_NAME).unwrap().unwrap();
    String::from_utf8(bytes).unwrap()
}

fn write(dir: &TestDir, text: &str) {
    dir.data_dir().write(FILE_NAME, text.as_bytes()).unwrap();
}

#[test]
fn without_a_file_the_list_is_empty_and_nothing_is_written() {
    let dir = TestDir::new("shelf-first-run");
    let loaded = load(&dir.data_dir());
    assert_eq!(loaded.value, Saved::default());
    assert_eq!(loaded.note, None);
    assert!(!dir.data_dir().root().exists());
}

#[test]
fn the_file_holds_paths_and_moments_and_nothing_else() {
    let dir = TestDir::new("shelf-layout");
    let shelf = shelf_of(&["C:\\photos\\caf\u{e9}.jpg", "D:\\work\\plan.pdf"], 1_700);
    save(&dir.data_dir(), &shelf).unwrap();
    let expected = "{\n  \"version\": 1,\n  \"items\": [\n    {\n      \
        \"path\": \"C:\\\\photos\\\\caf\u{e9}.jpg\",\n      \"added\": 1700\n    },\n    {\n      \
        \"path\": \"D:\\\\work\\\\plan.pdf\",\n      \"added\": 1700\n    }\n  ]\n}\n";
    assert_eq!(text_on_disk(&dir), expected);
    assert_eq!(files(&dir), [FILE_NAME]);
}

#[test]
fn a_saved_shelf_loads_again_in_the_same_order() {
    let dir = TestDir::new("shelf-roundtrip");
    let data = dir.data_dir();
    let mut shelf = shelf_of(&["C:\\a.txt", "C:\\b.txt"], 10);
    shelf.keep([(PathBuf::from("C:\\c.txt"), FILE)], 20);
    save(&data, &shelf).unwrap();

    let loaded = load(&data);
    assert_eq!(loaded.note, None);
    assert_eq!(loaded.value.left_out, 0);
    let restored = Shelf::restore(loaded.value.entries, |_| FILE);
    let summary = |shelf: &Shelf| -> Vec<(PathBuf, u64)> {
        let items = shelf.items().iter();
        items
            .map(|item| (item.path.clone(), item.added_ms))
            .collect()
    };
    assert_eq!(summary(&restored), summary(&shelf));
    assert_eq!(restored.items()[0].path, PathBuf::from("C:\\c.txt"));
}

#[test]
fn an_empty_shelf_saves_an_empty_list() {
    let dir = TestDir::new("shelf-empty");
    let data = dir.data_dir();
    save(&data, &shelf_of(&["C:\\a.txt"], 1)).unwrap();
    save(&data, &Shelf::default()).unwrap();
    assert_eq!(load(&data).value, Saved::default());
    assert_eq!(files(&dir), [FILE_NAME]);
}

#[test]
fn a_name_that_is_not_valid_unicode_survives() {
    // A lone surrogate: a legal file name on Windows, not legal in text.
    let odd = PathBuf::from(OsString::from_wide(&[
        u16::from(b'C'),
        u16::from(b':'),
        u16::from(b'\\'),
        0xD800,
        u16::from(b'.'),
        u16::from(b'x'),
    ]));
    assert!(odd.to_str().is_none());
    let dir = TestDir::new("shelf-wide");
    let mut shelf = Shelf::default();
    shelf.keep([(odd.clone(), FILE)], 7);
    save(&dir.data_dir(), &shelf).unwrap();

    assert!(text_on_disk(&dir).contains("\"wide\""));
    let loaded = load(&dir.data_dir());
    assert_eq!(loaded.value.entries, [(odd, 7)]);
}

#[test]
fn saving_never_touches_the_kept_files() {
    let dir = TestDir::new("shelf-hands-off");
    let kept = dir.path().join("precious.txt");
    fs::write(&kept, b"do not touch").unwrap();
    let before = fs::metadata(&kept).unwrap().modified().unwrap();

    let data = dir.data_dir();
    let mut shelf = Shelf::default();
    shelf.keep([(kept.clone(), crate::shelf::disk::look(&kept))], 1);
    save(&data, &shelf).unwrap();
    let mut restored = Shelf::restore(load(&data).value.entries, crate::shelf::disk::look);
    assert!(!restored.items()[0].missing);
    restored.clear();
    save(&data, &restored).unwrap();

    assert_eq!(fs::read(&kept).unwrap(), b"do not touch");
    assert_eq!(fs::metadata(&kept).unwrap().modified().unwrap(), before);
    assert_eq!(dir.file_names(), ["data", "precious.txt"]);
}

#[test]
fn a_file_that_is_not_a_list_is_set_aside_and_the_list_starts_empty() {
    let damaged = [
        "",
        "not json",
        "[]",
        "{}",
        "{\"version\": 1}",
        "{\"version\": 1, \"items\": {}}",
        "{\"version\": \"1\", \"items\": []}",
        "{\"version\": 0, \"items\": []}",
        "{\"items\": []}",
        "{\"version\": 1, \"items\": [",
    ];
    for (number, text) in damaged.iter().enumerate() {
        let dir = TestDir::new(&format!("shelf-damaged-{number}"));
        write(&dir, text);
        let loaded = load(&dir.data_dir());
        assert_eq!(loaded.value, Saved::default(), "{text:?}");
        let copy = format!("{FILE_NAME}.bad-1");
        let expected = Note::Damaged {
            kept_as: Some(copy.clone()),
        };
        assert_eq!(loaded.note, Some(expected), "{text:?}");
        let kept = dir.data_dir().read(&copy).unwrap().unwrap();
        assert_eq!(kept, text.as_bytes());
    }
}

#[test]
fn a_list_from_a_newer_version_is_set_aside_not_guessed_at() {
    let dir = TestDir::new("shelf-newer");
    let newer = "{\"version\": 2, \"items\": [{\"where\": \"C:\\\\a.txt\"}]}";
    write(&dir, newer);
    let loaded = load(&dir.data_dir());
    assert_eq!(loaded.value, Saved::default());
    assert!(matches!(
        loaded.note,
        Some(Note::Damaged { kept_as: Some(_) })
    ));
    // The next save replaces the list; the newer one is still there.
    save(&dir.data_dir(), &Shelf::default()).unwrap();
    let copy = dir.data_dir().read("shelf.json.bad-1").unwrap().unwrap();
    assert_eq!(copy, newer.as_bytes());
}

#[test]
fn entries_that_make_no_sense_are_left_out_and_the_rest_loads() {
    let dir = TestDir::new("shelf-entries");
    write(
        &dir,
        r#"{"version": 1, "extra": true, "items": [
            {"path": "C:\\good.txt", "added": 5, "extra": [1]},
            "C:\\just a string.txt",
            {"added": 5},
            {"path": 12},
            {"path": "relative.txt", "added": 5},
            {"path": ""},
            {"wide": [67, 58, 92, 70000]},
            {"wide": "C:\\x"},
            {"wide": [67, 58, 92, 120]},
            {"path": "C:\\no moment.txt"},
            {"path": "C:\\odd moment.txt", "added": -4},
            null
        ]}"#,
    );
    let loaded = load(&dir.data_dir());
    assert_eq!(loaded.note, None);
    assert_eq!(
        loaded.value.entries,
        [
            (PathBuf::from("C:\\good.txt"), 5),
            (PathBuf::from("C:\\x"), 0),
            (PathBuf::from("C:\\no moment.txt"), 0),
            (PathBuf::from("C:\\odd moment.txt"), 0),
        ]
    );
    assert_eq!(loaded.value.left_out, 8);
    assert_eq!(files(&dir), [FILE_NAME]);
}

#[test]
fn every_failure_has_a_sentence_in_both_languages() {
    let damaged = Note::Damaged { kept_as: None };
    let unreadable = Note::Unreadable(StorageError::TooLarge(FILE_NAME.to_owned()));
    for lang in Lang::ALL {
        let sentences = [
            note_sentence(&damaged, lang),
            note_sentence(&unreadable, lang),
            save_failed_sentence(lang),
        ];
        assert!(sentences.iter().all(|sentence| !sentence.is_empty()));
        assert_ne!(sentences[0], sentences[1]);
        assert_ne!(sentences[1], sentences[2]);
    }
}
