//! Entries that are there but stale: the app was moved, the language
//! changed, or someone edited them. Nothing is repaired until the user
//! flips the switch.

use super::*;

const THERE: &str = r"D:\Tools\Notch\notch.exe";
const THERE_COMMAND: &str = r#""D:\Tools\Notch\notch.exe" --keep "%1""#;
const HERE_COMMAND: &str = r#""C:\Program Files\Notch\notch.exe" --keep "%1""#;

#[test]
fn a_moved_app_is_noticed_and_nothing_changes_until_the_switch_is_flipped() {
    let mut scene = Scene::new();
    scene.menu.enable(Lang::Nl).unwrap();
    let written = snapshot(&scene.classes);
    let changes = scene.classes.changes();

    let mut moved = scene.seen_from(THERE);
    assert_eq!(moved.status(Lang::Nl), Ok(Status::Moved));
    assert!(Status::Moved.is_on());
    assert_eq!(moved.is_enabled(Lang::Nl), Ok(true));
    // Looking repaired nothing: the entries still start the old copy.
    assert_eq!(scene.classes.changes(), changes);
    assert_eq!(snapshot(&scene.classes), written);
    assert_eq!(
        scene.classes.text(KEEP_COMMAND, "").as_deref(),
        Some(HERE_COMMAND)
    );

    assert_eq!(moved.enable(Lang::Nl), Ok(()));
    assert_eq!(moved.status(Lang::Nl), Ok(Status::On));
    assert_eq!(
        scene.classes.text(KEEP_COMMAND, "").as_deref(),
        Some(THERE_COMMAND)
    );
    assert_eq!(
        scene.classes.text(KEEP, "Icon").as_deref(),
        Some(r"D:\Tools\Notch\notch.exe,0")
    );
    // And the copy in the old place now sees entries that are not its own.
    assert_eq!(scene.menu.status(Lang::Nl), Ok(Status::Moved));
}

#[test]
fn switching_off_after_the_app_moved_removes_the_entries_of_the_old_place() {
    let mut scene = Scene::new();
    let before = snapshot(&scene.classes);
    scene.menu.enable(Lang::Nl).unwrap();

    let mut moved = scene.seen_from(THERE);
    assert_eq!(moved.disable(), Ok(()));

    assert_eq!(snapshot(&scene.classes), before);
    assert_eq!(moved.status(Lang::Nl), Ok(Status::Off));
    assert!(!scene.has_record());
}

#[test]
fn the_same_place_written_another_way_is_not_a_move() {
    let mut scene = Scene::new();
    scene.menu.enable(Lang::Nl).unwrap();
    let same = scene.seen_from("c:/program files/NOTCH/notch.exe");
    // The place is the same; what would be written now is spelled
    // differently, which only a flip of the switch brings in line.
    assert_eq!(same.status(Lang::Nl), Ok(Status::Changed));
}

#[test]
fn another_language_shows_as_changed_and_is_rewritten_on_the_switch() {
    let mut scene = Scene::new();
    scene.menu.enable(Lang::Nl).unwrap();
    let changes = scene.classes.changes();

    assert_eq!(scene.menu.status(Lang::En), Ok(Status::Changed));
    assert!(Status::Changed.is_on());
    assert_eq!(scene.classes.changes(), changes);
    assert_eq!(
        scene.classes.text(KEEP, "").as_deref(),
        Some("Vastmaken in Notch")
    );

    scene.menu.enable(Lang::En).unwrap();
    assert_eq!(scene.menu.status(Lang::En), Ok(Status::On));
    assert_eq!(
        scene.classes.text(KEEP, "").as_deref(),
        Some("Keep in Notch")
    );
}

#[test]
fn switching_on_twice_leaves_the_same_entries_as_once() {
    let mut scene = Scene::new();
    scene.menu.enable(Lang::Nl).unwrap();
    let once = snapshot(&scene.classes);

    scene.menu.enable(Lang::Nl).unwrap();
    assert_eq!(snapshot(&scene.classes), once);
    assert_eq!(scene.menu.status(Lang::Nl), Ok(Status::On));

    let mut fresh = Scene::new();
    let before = snapshot(&fresh.classes);
    fresh.menu.enable(Lang::Nl).unwrap();
    fresh.menu.enable(Lang::Nl).unwrap();
    fresh.menu.disable().unwrap();
    assert_eq!(snapshot(&fresh.classes), before);
}

#[test]
fn an_entry_that_was_removed_by_hand_shows_as_changed_and_comes_back() {
    let mut scene = Scene::new();
    let before = snapshot(&scene.classes);
    scene.menu.enable(Lang::Nl).unwrap();
    let whole = snapshot(&scene.classes);
    let mut by_hand = scene.classes.clone();
    by_hand.remove_value(KEEP_COMMAND, "").unwrap();
    by_hand.remove_empty(KEEP_COMMAND).unwrap();

    assert_eq!(scene.menu.status(Lang::Nl), Ok(Status::Changed));
    scene.menu.enable(Lang::Nl).unwrap();
    assert_eq!(snapshot(&scene.classes), whole);
    assert_eq!(scene.menu.status(Lang::Nl), Ok(Status::On));

    scene.menu.disable().unwrap();
    assert_eq!(snapshot(&scene.classes), before);
}

#[test]
fn entries_that_were_all_removed_by_hand_are_off() {
    let mut scene = Scene::new();
    let before = snapshot(&scene.classes);
    scene.menu.enable(Lang::Nl).unwrap();
    let mut by_hand = scene.classes.clone();
    for key in [KEEP, CONVERT, SEND] {
        let command = format!(r"{key}\command");
        by_hand.remove_value(&command, "").unwrap();
        by_hand.remove_empty(&command).unwrap();
        for name in ["", "Icon", "MultiSelectModel"] {
            by_hand.remove_value(key, name).unwrap();
        }
        by_hand.remove_empty(key).unwrap();
    }
    assert_eq!(snapshot(&scene.classes), before);

    assert_eq!(scene.menu.status(Lang::Nl), Ok(Status::Off));
    // Switching off only has the record left to clear away.
    let changes = scene.classes.changes();
    scene.menu.disable().unwrap();
    assert_eq!(scene.classes.changes(), changes);
    assert!(!scene.has_record());
}

#[test]
fn a_text_that_was_changed_by_hand_is_not_ours_to_remove() {
    let mut scene = Scene::new();
    scene.menu.enable(Lang::Nl).unwrap();
    scene.classes.insert_value(KEEP, "", "Mijn eigen tekst");
    assert_eq!(scene.menu.status(Lang::Nl), Ok(Status::Changed));

    scene.menu.disable().unwrap();

    // The value that is no longer what was written stays, in its key.
    let kept = scene.classes.key(KEEP).unwrap();
    assert_eq!(
        kept.values,
        [(String::new(), Some("Mijn eigen tekst".to_owned()))]
    );
    assert!(kept.subkeys.is_empty());
    assert_eq!(scene.classes.key(CONVERT), None);
    assert_eq!(scene.classes.key(SEND), None);
}

#[test]
fn switching_on_brings_a_text_that_was_changed_by_hand_back_in_line() {
    let mut scene = Scene::new();
    let before = snapshot(&scene.classes);
    scene.menu.enable(Lang::Nl).unwrap();
    scene.classes.insert_value(KEEP, "", "Mijn eigen tekst");

    // The entry is the app's own, so the user's switch writes it again.
    assert_eq!(scene.menu.enable(Lang::Nl), Ok(()));
    assert_eq!(scene.menu.status(Lang::Nl), Ok(Status::On));
    assert_eq!(
        scene.classes.text(KEEP, "").as_deref(),
        Some("Vastmaken in Notch")
    );
    scene.menu.disable().unwrap();
    assert_eq!(snapshot(&scene.classes), before);
}

#[test]
fn keys_that_were_made_on_the_way_stay_ours_through_a_repair() {
    let mut scene = Scene::over(FakeClasses::new());
    scene.menu.enable(Lang::Nl).unwrap();
    // Another entry keeps the keys above in place during the repair.
    scene.classes.insert_key(OTHER);
    scene.menu.enable(Lang::En).unwrap();

    let mut by_hand = scene.classes.clone();
    by_hand.remove_empty(OTHER).unwrap();
    scene.menu.disable().unwrap();
    assert!(scene.classes.paths().is_empty());
}
