use std::path::Path;

use super::fake::FakeClasses;
use super::*;
use crate::storage::testing::TestDir;

mod failures;
mod repair;

const HERE: &str = r"C:\Program Files\Notch\notch.exe";
const RECORD: &str = "explorer-menu.json";
const KEEP: &str = r"*\shell\Notch.Keep";
const KEEP_COMMAND: &str = r"*\shell\Notch.Keep\command";
const CONVERT: &str = r"*\shell\Notch.Convert";
const SEND: &str = r"*\shell\Notch.Send";
const OTHER: &str = r"*\shell\Open with IntelliJ IDEA";
const OTHER_COMMAND: &str = r#""C:\Program Files\JetBrains\idea64.exe" "%1""#;
const ACCESS_DENIED: u32 = 5;

/// Everything in the fake: each key with what it holds.
type Snapshot = Vec<(String, Contents)>;

fn snapshot(classes: &FakeClasses) -> Snapshot {
    classes
        .paths()
        .into_iter()
        .map(|path| {
            let contents = classes.key(&path).unwrap();
            (path, contents)
        })
        .collect()
}

/// Classes that already hold the entry of another program, as on most
/// PCs, and the app's view of them from `exe`.
struct Scene {
    classes: FakeClasses,
    dir: TestDir,
    menu: ExplorerMenu,
}

impl Scene {
    fn new() -> Self {
        let classes = FakeClasses::new();
        classes.insert_value(OTHER, "", "Edit with IntelliJ IDEA");
        classes.insert_value(&format!(r"{OTHER}\command"), "", OTHER_COMMAND);
        Self::over(classes)
    }

    /// The app's view of classes that are set up already.
    fn over(classes: FakeClasses) -> Self {
        let dir = TestDir::new("explorer-menu");
        let menu = ExplorerMenu::new(Box::new(classes.clone()), dir.data_dir(), Path::new(HERE));
        Self { classes, dir, menu }
    }

    /// The same classes and the same data folder, seen from a copy of the
    /// app in another place.
    fn seen_from(&self, exe: &str) -> ExplorerMenu {
        let classes = Box::new(self.classes.clone());
        ExplorerMenu::new(classes, self.dir.data_dir(), Path::new(exe))
    }

    fn has_record(&self) -> bool {
        self.dir.data_dir().read(RECORD).unwrap().is_some()
    }
}

#[test]
fn it_is_off_until_the_switch_is_flipped() {
    let scene = Scene::new();
    let before = snapshot(&scene.classes);

    assert_eq!(scene.menu.status(Lang::Nl), Ok(Status::Off));
    assert_eq!(scene.menu.is_enabled(Lang::Nl), Ok(false));
    // Looking changes nothing.
    assert_eq!(scene.classes.changes(), 0);
    assert_eq!(snapshot(&scene.classes), before);
    assert!(!scene.has_record());
}

#[test]
fn switching_on_writes_the_three_entries_under_our_own_names() {
    let mut scene = Scene::new();
    assert_eq!(scene.menu.enable(Lang::Nl), Ok(()));

    let entry = scene.classes.key(KEEP).unwrap();
    let text = |name: &str, text: &str| (name.to_owned(), Some(text.to_owned()));
    assert_eq!(
        entry.values,
        [
            text("", "Vastmaken in Notch"),
            text("Icon", r"C:\Program Files\Notch\notch.exe,0"),
            text("MultiSelectModel", "Player"),
        ]
    );
    assert_eq!(entry.subkeys, ["command"]);
    assert_eq!(
        scene.classes.text(KEEP_COMMAND, "").as_deref(),
        Some(r#""C:\Program Files\Notch\notch.exe" --keep "%1""#)
    );
    assert_eq!(
        scene.classes.text(CONVERT, "").as_deref(),
        Some("Omzetten met Notch")
    );
    assert_eq!(
        scene.classes.text(SEND, "").as_deref(),
        Some("Naar je telefoon met Notch")
    );
    // A key and three values, then a key and one value, for each entry.
    assert_eq!(scene.classes.changes(), 18);
    assert_eq!(scene.menu.status(Lang::Nl), Ok(Status::On));
    assert_eq!(scene.menu.is_enabled(Lang::Nl), Ok(true));
    assert!(scene.has_record());
}

#[test]
fn switching_off_removes_exactly_what_was_written() {
    let mut scene = Scene::new();
    let before = snapshot(&scene.classes);
    scene.menu.enable(Lang::En).unwrap();
    assert_ne!(snapshot(&scene.classes), before);

    assert_eq!(scene.menu.disable(), Ok(()));

    assert_eq!(snapshot(&scene.classes), before);
    assert_eq!(scene.menu.status(Lang::En), Ok(Status::Off));
    assert!(!scene.has_record());
    // Off twice is as good as off once.
    let changes = scene.classes.changes();
    assert_eq!(scene.menu.disable(), Ok(()));
    assert_eq!(scene.classes.changes(), changes);
}

#[test]
fn the_entries_of_other_programs_are_never_touched() {
    let mut scene = Scene::new();
    for on in [true, true, false, false, true, false] {
        scene.menu.switch(on, Lang::Nl).unwrap();
        assert_eq!(
            scene.classes.text(OTHER, "").as_deref(),
            Some("Edit with IntelliJ IDEA")
        );
        assert_eq!(
            scene
                .classes
                .text(&format!(r"{OTHER}\command"), "")
                .as_deref(),
            Some(OTHER_COMMAND)
        );
    }
    let command = format!(r"{OTHER}\command");
    assert_eq!(
        scene.classes.paths(),
        ["*", r"*\shell", OTHER, command.as_str()]
    );
}

#[test]
fn the_keys_above_the_entries_are_made_when_missing_and_removed_again() {
    let mut scene = Scene::over(FakeClasses::new());
    scene.menu.enable(Lang::Nl).unwrap();
    assert!(scene.classes.key(r"*\shell").is_some());
    assert_eq!(scene.classes.changes(), 20);

    scene.menu.disable().unwrap();
    assert!(scene.classes.paths().is_empty());
}

#[test]
fn a_key_above_the_entries_that_another_program_came_to_use_stays() {
    let mut scene = Scene::over(FakeClasses::new());
    scene.menu.enable(Lang::Nl).unwrap();
    scene
        .classes
        .insert_value(OTHER, "", "Edit with IntelliJ IDEA");

    scene.menu.disable().unwrap();

    assert_eq!(scene.classes.paths(), ["*", r"*\shell", OTHER]);
    assert_eq!(scene.menu.status(Lang::Nl), Ok(Status::Off));
}

#[test]
fn a_key_of_another_program_under_one_of_our_names_is_left_alone_and_reported() {
    let mut scene = Scene::new();
    scene
        .classes
        .insert_value(CONVERT, "", "Convert with Other");
    let foreign_command = r#""C:\Other\other.exe" "%1""#;
    scene
        .classes
        .insert_value(&format!(r"{CONVERT}\command"), "", foreign_command);
    let before = snapshot(&scene.classes);

    assert_eq!(scene.menu.status(Lang::Nl), Ok(Status::NameTaken));
    assert!(!Status::NameTaken.is_on());
    assert_eq!(scene.menu.enable(Lang::Nl), Err(MenuError::NameTaken));
    // Not even the two entries whose names were free are written.
    assert_eq!(scene.classes.changes(), 0);
    assert_eq!(snapshot(&scene.classes), before);
    assert!(!scene.has_record());

    // Nor is it ours to remove.
    assert_eq!(scene.menu.disable(), Ok(()));
    assert_eq!(scene.classes.changes(), 0);
    assert_eq!(snapshot(&scene.classes), before);
}

#[test]
fn a_key_under_our_name_that_holds_what_we_would_write_is_taken_as_ours() {
    // As after the data folder was lost while the switch was on.
    let mut scene = Scene::new();
    let before = snapshot(&scene.classes);
    scene.menu.enable(Lang::Nl).unwrap();
    scene.dir.data_dir().remove(RECORD).unwrap();
    assert_eq!(scene.menu.status(Lang::Nl), Ok(Status::NameTaken));

    assert_eq!(scene.menu.enable(Lang::Nl), Ok(()));
    assert_eq!(scene.menu.status(Lang::Nl), Ok(Status::On));
    scene.menu.disable().unwrap();
    assert_eq!(snapshot(&scene.classes), before);
}

#[test]
fn a_key_under_our_name_that_holds_anything_else_is_not_taken() {
    let changes: [fn(&FakeClasses); 5] = [
        |classes: &FakeClasses| classes.insert_value(KEEP, "", "Vastmaken"),
        |classes: &FakeClasses| classes.insert_value(KEEP, "Extended", ""),
        |classes: &FakeClasses| classes.insert_other_value(KEEP, "Icon"),
        |classes: &FakeClasses| classes.insert_key(&format!(r"{KEEP}\DropTarget")),
        |classes: &FakeClasses| classes.insert_value(KEEP_COMMAND, "", "calc.exe"),
    ];
    for change in changes {
        let mut scene = Scene::new();
        scene.menu.enable(Lang::Nl).unwrap();
        scene.dir.data_dir().remove(RECORD).unwrap();
        change(&scene.classes);
        let before = snapshot(&scene.classes);
        let written = scene.classes.changes();

        assert_eq!(scene.menu.enable(Lang::Nl), Err(MenuError::NameTaken));
        assert_eq!(scene.classes.changes(), written);
        assert_eq!(snapshot(&scene.classes), before);
        assert!(!scene.has_record());
    }
}

#[test]
fn what_another_program_put_into_our_keys_stays_when_switching_off() {
    let mut scene = Scene::new();
    scene.menu.enable(Lang::Nl).unwrap();
    scene.classes.insert_value(KEEP, "Extended", "");
    scene.classes.insert_key(&format!(r"{SEND}\DropTarget"));

    scene.menu.disable().unwrap();

    let kept = scene.classes.key(KEEP).unwrap();
    assert_eq!(kept.values, [("Extended".to_owned(), Some(String::new()))]);
    assert!(kept.subkeys.is_empty());
    let send = scene.classes.key(SEND).unwrap();
    assert!(send.values.is_empty());
    assert_eq!(send.subkeys, ["DropTarget"]);
    assert_eq!(scene.classes.key(CONVERT), None);
    assert!(!scene.has_record());
}

#[test]
fn a_program_in_a_place_no_command_can_name_gets_no_entries() {
    let scene = Scene::new();
    let mut menu = scene.seen_from(r"C:\100% apps\notch.exe");
    assert_eq!(menu.enable(Lang::Nl), Err(MenuError::Place));
    assert_eq!(scene.classes.changes(), 0);
    assert!(!scene.has_record());
    assert_eq!(menu.status(Lang::Nl), Ok(Status::Off));
}

#[test]
fn every_error_has_a_sentence_in_both_languages() {
    assert_eq!(
        MenuError::Registry(ACCESS_DENIED).sentence(Lang::Nl),
        "Het menu van Verkenner kon niet worden aangepast. (5)"
    );
    assert_eq!(
        MenuError::Registry(ACCESS_DENIED).sentence(Lang::En),
        "The Explorer menu could not be changed. (5)"
    );
    for error in [MenuError::NameTaken, MenuError::Record, MenuError::Place] {
        for lang in Lang::ALL {
            assert!(error.sentence(lang).ends_with('.'));
        }
    }
}

#[test]
fn another_language_rewrites_only_what_is_as_it_was_written() {
    let mut scene = Scene::new();
    assert_eq!(scene.menu.enable(Lang::Nl), Ok(()));
    assert_eq!(scene.menu.translate(Lang::En), Ok(()));
    assert_eq!(scene.menu.status(Lang::En), Ok(Status::On));

    // Another copy of the app does not point the entries at itself.
    let before = snapshot(&scene.classes);
    let mut elsewhere = scene.seen_from(r"D:\Tools\notch.exe");
    assert_eq!(elsewhere.translate(Lang::Nl), Ok(()));
    assert_eq!(snapshot(&scene.classes), before);

    // Nor is what was changed by hand written over.
    scene.classes.insert_value(KEEP, "", "Mine");
    let before = snapshot(&scene.classes);
    assert_eq!(scene.menu.translate(Lang::Nl), Ok(()));
    assert_eq!(snapshot(&scene.classes), before);
}
