use super::testing::TestDir;
use super::*;

/// A parser that takes a file of digits for a number.
fn number(bytes: &[u8]) -> Option<u32> {
    std::str::from_utf8(bytes).ok()?.trim().parse().ok()
}

fn data_files(dir: &TestDir) -> Vec<String> {
    TestDir::names_in(dir.data_dir().root())
}

#[test]
fn what_is_written_reads_back() {
    let dir = TestDir::new("storage-roundtrip");
    let data = dir.data_dir();
    data.write("settings.json", b"{\"a\": 1}").unwrap();
    assert_eq!(data.read("settings.json"), Ok(Some(b"{\"a\": 1}".to_vec())));
    data.write("empty.json", b"").unwrap();
    assert_eq!(data.read("empty.json"), Ok(Some(Vec::new())));
}

#[test]
fn a_missing_file_reads_as_nothing() {
    let dir = TestDir::new("storage-missing");
    let data = dir.data_dir();
    // Neither the file nor the data folder exists yet.
    assert_eq!(data.read("settings.json"), Ok(None));
    assert_eq!(data.read("notes/today.json"), Ok(None));
    assert!(!data.root().exists(), "reading must not create anything");
}

#[test]
fn writing_creates_the_folder_and_subfolders() {
    let dir = TestDir::new("storage-folders");
    let data = dir.data_dir();
    data.write("notes/2026/today.json", b"[]").unwrap();
    assert_eq!(
        data.path("notes/2026/today.json").ok(),
        Some(data.root().join("notes").join("2026").join("today.json"))
    );
    assert_eq!(data.read("notes/2026/today.json"), Ok(Some(b"[]".to_vec())));
}

#[test]
fn writing_again_replaces_the_content_and_leaves_no_other_file() {
    let dir = TestDir::new("storage-replace");
    let data = dir.data_dir();
    data.write("settings.json", b"a long first version")
        .unwrap();
    data.write("settings.json", b"short").unwrap();
    assert_eq!(data.read("settings.json"), Ok(Some(b"short".to_vec())));
    assert_eq!(data_files(&dir), ["settings.json"]);
}

#[test]
fn a_write_that_fails_keeps_what_was_there() {
    let dir = TestDir::new("storage-failed-write");
    let data = dir.data_dir();
    // A folder stands where the file should go.
    fs::create_dir_all(data.root().join("settings.json")).unwrap();
    fs::write(
        data.root().join("settings.json").join("inside.txt"),
        "keep me",
    )
    .unwrap();

    let error = data.write("settings.json", b"new").unwrap_err();
    assert!(matches!(&error, StorageError::Io { name, .. } if name == "settings.json"));
    assert_eq!(data_files(&dir), ["settings.json"]);
    let inside = data.root().join("settings.json").join("inside.txt");
    assert_eq!(fs::read(inside).unwrap(), b"keep me");
}

#[test]
fn names_outside_the_data_folder_are_refused_everywhere() {
    let dir = TestDir::new("storage-names");
    let data = dir.data_dir();
    for name in ["../outside.json", "C:/outside.json", "a\\b.json", "", "nul"] {
        let refused = StorageError::BadName(name.to_owned());
        assert_eq!(data.path(name), Err(refused.clone()), "{name}");
        assert_eq!(data.read(name), Err(refused.clone()), "{name}");
        assert_eq!(data.write(name, b"x"), Err(refused), "{name}");
        let loaded = data.load(name, number);
        assert_eq!(loaded.value, 0);
        assert!(matches!(
            loaded.note,
            Some(Note::Unreadable(StorageError::BadName(_)))
        ));
    }
    assert!(!data.root().exists());
    assert_eq!(dir.file_names(), Vec::<String>::new());
}

#[test]
fn a_file_past_the_size_limit_is_not_read() {
    let dir = TestDir::new("storage-limit");
    let path = dir.path().join("file.bin");
    fs::write(&path, [7_u8; 10]).unwrap();
    assert_eq!(read_limited(&path, 10), Ok(Some(vec![7; 10])));
    assert_eq!(read_limited(&path, 11), Ok(Some(vec![7; 10])));
    assert_eq!(read_limited(&path, 9), Err(ReadProblem::TooLarge));
    assert_eq!(read_limited(&path, 0), Err(ReadProblem::TooLarge));
    assert_eq!(read_limited(&dir.path().join("none.bin"), 0), Ok(None));
}

#[test]
fn errors_read_as_short_sentences() {
    let too_large = StorageError::TooLarge("notes.json".to_owned());
    assert_eq!(too_large.to_string(), "notes.json is too large to read");
    let bad_name = StorageError::BadName("../x".to_owned());
    assert_eq!(
        bad_name.to_string(),
        "\"../x\" is not a file name the app can use"
    );
    let denied = io_error("settings.json", io::ErrorKind::PermissionDenied);
    assert_eq!(denied.to_string(), "settings.json: permission denied");
}

#[test]
fn loading_a_missing_file_gives_the_defaults_quietly() {
    let dir = TestDir::new("storage-load-missing");
    let loaded = dir.data_dir().load("count.txt", number);
    assert_eq!(
        loaded,
        Loaded {
            value: 0,
            note: None
        }
    );
    assert!(!dir.data_dir().root().exists());
}

#[test]
fn loading_a_good_file_gives_its_content() {
    let dir = TestDir::new("storage-load-good");
    let data = dir.data_dir();
    data.write("count.txt", b"42\n").unwrap();
    assert_eq!(
        data.load("count.txt", number),
        Loaded {
            value: 42,
            note: None
        }
    );
    assert_eq!(data_files(&dir), ["count.txt"]);
}

#[test]
fn a_damaged_file_is_copied_aside_and_the_defaults_come_back() {
    let dir = TestDir::new("storage-damaged");
    let data = dir.data_dir();
    data.write("count.txt", b"forty-two").unwrap();

    let loaded = data.load("count.txt", number);
    assert_eq!(loaded.value, 0);
    let kept_as = Some("count.txt.bad-1".to_owned());
    assert_eq!(loaded.note, Some(Note::Damaged { kept_as }));
    assert_eq!(
        data.read("count.txt.bad-1"),
        Ok(Some(b"forty-two".to_vec()))
    );
    // The damaged file itself is not touched: only a save replaces it.
    assert_eq!(data.read("count.txt"), Ok(Some(b"forty-two".to_vec())));
    assert_eq!(data_files(&dir), ["count.txt", "count.txt.bad-1"]);
}

#[test]
fn the_same_damage_is_copied_only_once() {
    let dir = TestDir::new("storage-damaged-again");
    let data = dir.data_dir();
    data.write("count.txt", b"forty-two").unwrap();
    for _ in 0..3 {
        let loaded = data.load("count.txt", number);
        let kept_as = Some("count.txt.bad-1".to_owned());
        assert_eq!(loaded.note, Some(Note::Damaged { kept_as }));
    }
    assert_eq!(data_files(&dir), ["count.txt", "count.txt.bad-1"]);
}

#[test]
fn an_earlier_copy_is_never_overwritten() {
    let dir = TestDir::new("storage-damaged-twice");
    let data = dir.data_dir();
    // A copy from long ago, and a file that merely has the next name.
    data.write("count.txt.bad-1", b"first damage").unwrap();
    data.write("count.txt.bad-2", b"something the user put here")
        .unwrap();

    data.write("count.txt", b"second damage").unwrap();
    let loaded = data.load("count.txt", number);
    let kept_as = Some("count.txt.bad-3".to_owned());
    assert_eq!(loaded.note, Some(Note::Damaged { kept_as }));

    data.write("count.txt", b"third damage!").unwrap();
    let loaded = data.load("count.txt", number);
    let kept_as = Some("count.txt.bad-4".to_owned());
    assert_eq!(loaded.note, Some(Note::Damaged { kept_as }));

    assert_eq!(
        data.read("count.txt.bad-1"),
        Ok(Some(b"first damage".to_vec()))
    );
    assert_eq!(
        data.read("count.txt.bad-2"),
        Ok(Some(b"something the user put here".to_vec()))
    );
    assert_eq!(
        data.read("count.txt.bad-3"),
        Ok(Some(b"second damage".to_vec()))
    );
    assert_eq!(
        data.read("count.txt.bad-4"),
        Ok(Some(b"third damage!".to_vec()))
    );
}

#[test]
fn when_every_copy_name_is_taken_nothing_is_copied_or_overwritten() {
    let dir = TestDir::new("storage-damaged-full");
    let data = dir.data_dir();
    for number in 1..=MAX_BAD_COPIES {
        let name = format!("count.txt.bad-{number}");
        data.write(&name, format!("old {number}").as_bytes())
            .unwrap();
    }
    data.write("count.txt", b"new damage").unwrap();

    let loaded = data.load("count.txt", number);
    assert_eq!(loaded.value, 0);
    assert_eq!(loaded.note, Some(Note::Damaged { kept_as: None }));
    for number in 1..=MAX_BAD_COPIES {
        let name = format!("count.txt.bad-{number}");
        let old = format!("old {number}").into_bytes();
        assert_eq!(data.read(&name), Ok(Some(old)));
    }
    assert_eq!(data_files(&dir).len(), MAX_BAD_COPIES as usize + 1);
}

#[test]
fn a_file_that_cannot_be_read_gives_the_defaults_and_says_so() {
    let dir = TestDir::new("storage-unreadable");
    let data = dir.data_dir();
    // A folder where the file should be cannot be opened as a file.
    fs::create_dir_all(data.root().join("count.txt")).unwrap();

    let loaded = data.load("count.txt", number);
    assert_eq!(loaded.value, 0);
    assert!(matches!(
        &loaded.note,
        Some(Note::Unreadable(StorageError::Io { name, .. })) if name == "count.txt"
    ));
    assert_eq!(data_files(&dir), ["count.txt"]);
}

#[test]
fn an_empty_file_counts_as_damaged_when_the_parser_says_so() {
    let dir = TestDir::new("storage-empty");
    let data = dir.data_dir();
    data.write("count.txt", b"").unwrap();
    let loaded = data.load("count.txt", number);
    let kept_as = Some("count.txt.bad-1".to_owned());
    assert_eq!(loaded.note, Some(Note::Damaged { kept_as }));
    assert_eq!(data.read("count.txt.bad-1"), Ok(Some(Vec::new())));
}
