//! What happens when the registry or the record lets the app down: the
//! menu is left as it was found, or the record still says what to remove.

use super::*;

/// How many changes switching on makes in classes that have the keys
/// above the entries, and in classes that lack them.
const CHANGES: u32 = 18;
const CHANGES_WITH_PARENTS: u32 = 20;

#[test]
fn a_registry_that_cannot_be_read_is_an_error_and_not_a_guess() {
    let mut scene = Scene::new();
    scene.classes.fail_with(Some(ACCESS_DENIED));

    let refused = MenuError::Registry(ACCESS_DENIED);
    assert_eq!(scene.menu.status(Lang::Nl), Err(refused));
    assert_eq!(scene.menu.is_enabled(Lang::Nl), Err(refused));
    assert_eq!(scene.menu.enable(Lang::Nl), Err(refused));
    assert_eq!(scene.classes.changes(), 0);
    assert!(!scene.has_record());
}

#[test]
fn nothing_is_written_without_a_record_of_it() {
    let mut scene = Scene::new();
    let before = snapshot(&scene.classes);
    // A file where the data folder has to be: the record cannot be saved.
    std::fs::write(scene.dir.data_dir().root(), b"in the way").unwrap();

    assert_eq!(scene.menu.enable(Lang::Nl), Err(MenuError::Record));

    assert_eq!(scene.classes.changes(), 0);
    assert_eq!(snapshot(&scene.classes), before);
}

#[test]
fn a_write_that_fails_half_way_is_rolled_back() {
    for with_parents in [true, false] {
        let total = if with_parents {
            CHANGES
        } else {
            CHANGES_WITH_PARENTS
        };
        for good in 0..total {
            let mut scene = if with_parents {
                Scene::new()
            } else {
                Scene::over(FakeClasses::new())
            };
            let before = snapshot(&scene.classes);
            scene.classes.fail_once_after(good, ACCESS_DENIED);

            assert_eq!(
                scene.menu.enable(Lang::Nl),
                Err(MenuError::Registry(ACCESS_DENIED)),
                "after {good} changes"
            );

            assert_eq!(snapshot(&scene.classes), before, "after {good} changes");
            assert!(!scene.has_record(), "after {good} changes");
            assert_eq!(scene.menu.status(Lang::Nl), Ok(Status::Off));
            // And the next try goes through.
            assert_eq!(scene.menu.enable(Lang::Nl), Ok(()));
            assert_eq!(scene.menu.status(Lang::Nl), Ok(Status::On));
        }
    }
}

#[test]
fn when_rolling_back_fails_too_the_record_says_what_is_left_to_remove() {
    for good in 1..CHANGES_WITH_PARENTS {
        let mut scene = Scene::over(FakeClasses::new());
        scene.classes.fail_after(good, ACCESS_DENIED);

        assert_eq!(
            scene.menu.enable(Lang::Nl),
            Err(MenuError::Registry(ACCESS_DENIED))
        );
        // Something was written and could not be taken out again.
        assert!(!scene.classes.paths().is_empty(), "after {good} changes");
        assert!(scene.has_record(), "after {good} changes");

        scene.classes.recover();
        assert_eq!(scene.menu.disable(), Ok(()));
        assert!(scene.classes.paths().is_empty(), "after {good} changes");
        assert!(!scene.has_record());
    }
}

#[test]
fn switching_off_that_fails_half_way_can_be_done_again() {
    let mut scene = Scene::new();
    let before = snapshot(&scene.classes);
    scene.menu.enable(Lang::Nl).unwrap();
    scene.classes.fail_after(5, ACCESS_DENIED);

    assert_eq!(
        scene.menu.disable(),
        Err(MenuError::Registry(ACCESS_DENIED))
    );
    assert!(scene.has_record());
    assert_ne!(snapshot(&scene.classes), before);

    scene.classes.recover();
    assert_eq!(scene.menu.disable(), Ok(()));
    assert_eq!(snapshot(&scene.classes), before);
    assert!(!scene.has_record());
}

#[test]
fn a_repair_that_fails_leaves_no_half_entries_behind() {
    let mut scene = Scene::new();
    let before = snapshot(&scene.classes);
    scene.menu.enable(Lang::Nl).unwrap();
    // Taking out the old entries works, writing the new ones stops.
    scene.classes.fail_once_after(CHANGES + 7, ACCESS_DENIED);

    assert_eq!(
        scene.menu.enable(Lang::En),
        Err(MenuError::Registry(ACCESS_DENIED))
    );

    assert_eq!(snapshot(&scene.classes), before);
    assert!(!scene.has_record());
    assert_eq!(scene.menu.status(Lang::En), Ok(Status::Off));
}

#[test]
fn a_record_that_cannot_be_read_stops_everything_and_is_kept() {
    let mut scene = Scene::new();
    scene.menu.enable(Lang::Nl).unwrap();
    let written = snapshot(&scene.classes);
    let changes = scene.classes.changes();
    let data = scene.dir.data_dir();
    data.write(RECORD, b"{ not a record").unwrap();

    assert_eq!(scene.menu.status(Lang::Nl), Err(MenuError::Record));
    assert_eq!(scene.menu.enable(Lang::Nl), Err(MenuError::Record));
    assert_eq!(scene.menu.disable(), Err(MenuError::Record));

    // Without knowing what was added nothing is removed or written, and
    // the unreadable record is not replaced by a fresh one.
    assert_eq!(scene.classes.changes(), changes);
    assert_eq!(snapshot(&scene.classes), written);
    assert_eq!(data.read(RECORD).unwrap().unwrap(), b"{ not a record");
}

#[test]
fn a_record_that_points_elsewhere_removes_nothing() {
    let mut scene = Scene::new();
    scene.menu.enable(Lang::Nl).unwrap();
    let written = snapshot(&scene.classes);
    let changes = scene.classes.changes();
    let data = scene.dir.data_dir();
    let record = String::from_utf8(data.read(RECORD).unwrap().unwrap()).unwrap();
    let doctored = record.replace("Notch.Keep", "Open with IntelliJ IDEA");
    assert_ne!(doctored, record);
    data.write(RECORD, doctored.as_bytes()).unwrap();

    assert_eq!(scene.menu.disable(), Err(MenuError::Record));
    assert_eq!(scene.classes.changes(), changes);
    assert_eq!(snapshot(&scene.classes), written);
}
