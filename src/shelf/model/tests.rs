//! The shelf as a list: keeping, taking off, moving, missing files, and
//! what a drag carries. Selecting has its own tests.

use std::collections::HashMap;

use super::*;

const FILE: Option<Facts> = Some(Facts {
    folder: false,
    size: Some(10),
});
const FOLDER: Option<Facts> = Some(Facts {
    folder: true,
    size: None,
});

fn path(name: &str) -> PathBuf {
    PathBuf::from(format!("C:\\files\\{name}"))
}

fn keep(shelf: &mut Shelf, names: &[&str]) -> Kept {
    let files: Vec<_> = names.iter().map(|name| (path(name), FILE)).collect();
    shelf.keep(files, 1_000)
}

fn names(shelf: &Shelf) -> Vec<&str> {
    shelf
        .items()
        .iter()
        .map(|item| item.name.as_str())
        .collect()
}

fn id(shelf: &Shelf, name: &str) -> ItemId {
    let found = shelf.items().iter().find(|item| item.name == name);
    found.unwrap().id
}

fn file_names(paths: &[PathBuf]) -> Vec<String> {
    let name = |path: &PathBuf| path.file_name().unwrap().to_string_lossy().into_owned();
    paths.iter().map(name).collect()
}

#[test]
fn a_kept_file_knows_its_name_kind_size_and_moment() {
    let mut shelf = Shelf::default();
    assert!(shelf.is_empty());
    let kept = shelf.keep(
        [(path("Holiday.JPG"), FILE), (path("Projects"), FOLDER)],
        42,
    );
    assert_eq!(kept.added.len(), 2);
    assert_eq!((kept.not_found, kept.over_limit), (0, 0));

    let photo = shelf.get(kept.added[0]).unwrap();
    assert_eq!(photo.path, path("Holiday.JPG"));
    assert_eq!(photo.name, "Holiday.JPG");
    assert_eq!(photo.kind, Kind::Image);
    assert_eq!(photo.size, Some(10));
    assert_eq!(photo.added_ms, 42);
    assert!(!photo.missing);

    let folder = shelf.get(kept.added[1]).unwrap();
    assert_eq!(folder.kind, Kind::Folder);
    assert_eq!(folder.size, None);
}

#[test]
fn new_files_go_in_front_in_the_order_they_came() {
    let mut shelf = Shelf::default();
    keep(&mut shelf, &["a", "b"]);
    let kept = keep(&mut shelf, &["c", "d"]);
    assert_eq!(names(&shelf), ["c", "d", "a", "b"]);
    assert_eq!(kept.added, [id(&shelf, "c"), id(&shelf, "d")]);
}

#[test]
fn a_file_is_kept_only_once() {
    let mut shelf = Shelf::default();
    keep(&mut shelf, &["a", "b"]);
    let kept = shelf.keep(
        [
            (PathBuf::from("c:\\FILES\\A"), FILE),
            (path("c"), FILE),
            (path("C"), FILE),
            (path("b"), FILE),
            (path("b"), FILE),
        ],
        2_000,
    );
    assert_eq!(names(&shelf), ["c", "a", "b"]);
    assert_eq!(kept.added, [id(&shelf, "c")]);
    assert_eq!(kept.known, [id(&shelf, "a"), id(&shelf, "b")]);
    // The file that was there keeps its place and its moment.
    assert_eq!(shelf.get(id(&shelf, "a")).unwrap().added_ms, 1_000);
}

#[test]
fn names_that_differ_beyond_ascii_case_are_told_apart_correctly() {
    assert!(same_path(
        &path("\u{c9}t\u{e9}.txt"),
        &path("\u{e9}T\u{c9}.TXT")
    ));
    assert!(!same_path(&path("a.txt"), &path("b.txt")));
    assert!(!same_path(&path("a.txt"), &path("a.txt ")));
}

#[test]
fn what_is_not_there_is_not_kept() {
    let mut shelf = Shelf::default();
    let kept = shelf.keep(
        [
            (path("gone.txt"), None),
            (PathBuf::from("relative.txt"), FILE),
            (path("here.txt"), FILE),
        ],
        0,
    );
    assert_eq!(names(&shelf), ["here.txt"]);
    assert_eq!(kept.not_found, 2);
}

#[test]
fn the_shelf_stops_taking_files_when_it_is_full() {
    let mut shelf = Shelf::default();
    let many: Vec<_> = (0..MAX_ITEMS + 3)
        .map(|number| (path(&format!("{number}.txt")), FILE))
        .collect();
    let kept = shelf.keep(many, 0);
    assert_eq!(kept.added.len(), MAX_ITEMS);
    assert_eq!(kept.over_limit, 3);
    assert_eq!(shelf.items().len(), MAX_ITEMS);

    // A file that is on the shelf already is still recognised.
    let kept = keep(&mut shelf, &["0.txt", "new.txt"]);
    assert_eq!(kept.known.len(), 1);
    assert_eq!(kept.over_limit, 1);
}

#[test]
fn a_drive_shows_its_whole_path_as_name() {
    let mut shelf = Shelf::default();
    shelf.keep([(PathBuf::from("D:\\"), FOLDER)], 0);
    assert_eq!(names(&shelf), ["D:\\"]);
}

#[test]
fn taking_files_off_hands_them_back_and_keeps_the_rest_in_order() {
    let mut shelf = Shelf::default();
    keep(&mut shelf, &["a", "b", "c", "d"]);
    let gone = shelf.remove(&[id(&shelf, "d"), id(&shelf, "b")]);
    let gone: Vec<&str> = gone.iter().map(|item| item.name.as_str()).collect();
    assert_eq!(gone, ["b", "d"]);
    assert_eq!(names(&shelf), ["a", "c"]);
    assert!(shelf.remove(&[]).is_empty());
}

#[test]
fn taking_off_the_selection() {
    let mut shelf = Shelf::default();
    keep(&mut shelf, &["a", "b", "c"]);
    shelf.click(id(&shelf, "a"), Mods::NONE);
    shelf.click(id(&shelf, "c"), Mods::CTRL);
    assert_eq!(shelf.remove_selected().len(), 2);
    assert_eq!(names(&shelf), ["b"]);
    assert_eq!(shelf.selected_count(), 0);
    assert!(shelf.remove_selected().is_empty());
}

#[test]
fn clearing_empties_the_shelf() {
    let mut shelf = Shelf::default();
    keep(&mut shelf, &["a", "b"]);
    shelf.select_all();
    assert_eq!(shelf.clear().len(), 2);
    assert!(shelf.is_empty());
    assert_eq!(shelf.selected_count(), 0);
    assert!(shelf.focused().is_none());
}

#[test]
fn ids_are_never_given_out_twice() {
    let mut shelf = Shelf::default();
    let first = keep(&mut shelf, &["a"]).added[0];
    shelf.clear();
    let second = keep(&mut shelf, &["a"]).added[0];
    assert_ne!(first, second);
    assert!(shelf.get(first).is_none());
}

#[test]
fn a_file_moves_to_another_place() {
    let mut shelf = Shelf::default();
    keep(&mut shelf, &["a", "b", "c", "d"]);
    assert!(shelf.move_to(id(&shelf, "a"), 2));
    assert_eq!(names(&shelf), ["b", "c", "a", "d"]);
    assert!(shelf.move_to(id(&shelf, "d"), 0));
    assert_eq!(names(&shelf), ["d", "b", "c", "a"]);
    // Past the end is the end.
    assert!(shelf.move_to(id(&shelf, "d"), 99));
    assert_eq!(names(&shelf), ["b", "c", "a", "d"]);
    assert!(!shelf.move_to(id(&shelf, "d"), 3));
    let gone = shelf.remove(&[id(&shelf, "a")])[0].id;
    assert!(!shelf.move_to(gone, 0));
}

#[test]
fn a_file_that_is_gone_is_marked_and_stays_on_the_shelf() {
    let mut shelf = Shelf::default();
    keep(&mut shelf, &["a.txt", "b.txt"]);
    let mut disk = HashMap::from([(
        path("a.txt"),
        Facts {
            folder: false,
            size: Some(25),
        },
    )]);

    assert!(shelf.refresh(|path| disk.get(path).copied()));
    assert_eq!(names(&shelf), ["a.txt", "b.txt"]);
    let a = shelf.get(id(&shelf, "a.txt")).unwrap();
    assert_eq!((a.missing, a.size), (false, Some(25)));
    let b = shelf.get(id(&shelf, "b.txt")).unwrap();
    // What was known about it stays, for showing.
    assert_eq!((b.missing, b.size, b.kind), (true, Some(10), Kind::Text));

    // Nothing new on disk: nothing changed.
    assert!(!shelf.refresh(|path| disk.get(path).copied()));

    // It comes back, for example when its drive is plugged in again.
    disk.insert(
        path("b.txt"),
        Facts {
            folder: false,
            size: Some(10),
        },
    );
    assert!(shelf.refresh(|path| disk.get(path).copied()));
    assert!(!shelf.get(id(&shelf, "b.txt")).unwrap().missing);
}

#[test]
fn only_the_user_takes_missing_files_off() {
    let mut shelf = Shelf::default();
    keep(&mut shelf, &["a", "b", "c"]);
    shelf.refresh(|found| (found != path("b")).then_some(FILE).flatten());
    assert_eq!(names(&shelf), ["a", "b", "c"]);
    let gone = shelf.remove_missing();
    assert_eq!(gone.len(), 1);
    assert_eq!(names(&shelf), ["a", "c"]);
}

#[test]
fn a_file_that_became_a_folder_changes_kind() {
    let mut shelf = Shelf::default();
    keep(&mut shelf, &["thing.txt"]);
    assert!(shelf.refresh(|_| FOLDER));
    let thing = &shelf.items()[0];
    assert_eq!((thing.kind, thing.size), (Kind::Folder, None));
}

#[test]
fn a_restored_shelf_has_the_saved_order_and_marks_what_is_gone() {
    let saved = vec![
        (path("b.png"), 20),
        (path("gone.pdf"), 10),
        (PathBuf::from("relative.txt"), 5),
        (path("B.PNG"), 30),
    ];
    let shelf = Shelf::restore(saved, |found| {
        (found != path("gone.pdf")).then_some(FILE).flatten()
    });
    assert_eq!(names(&shelf), ["b.png", "gone.pdf"]);
    let gone = &shelf.items()[1];
    assert!(gone.missing);
    assert_eq!((gone.kind, gone.size, gone.added_ms), (Kind::Pdf, None, 10));
    assert_eq!(shelf.items()[0].added_ms, 20);
    assert_eq!(shelf.selected_count(), 0);
}

#[test]
fn a_restored_shelf_holds_no_more_than_fits() {
    let saved = (0..MAX_ITEMS + 5).map(|number| (path(&format!("{number}")), 0));
    let shelf = Shelf::restore(saved, |_| FILE);
    assert_eq!(shelf.items().len(), MAX_ITEMS);
    assert_eq!(shelf.items()[0].name, "0");
}

#[test]
fn dragging_an_unselected_file_carries_just_that_file() {
    let mut shelf = Shelf::default();
    keep(&mut shelf, &["a", "b", "c"]);
    shelf.click(id(&shelf, "a"), Mods::NONE);
    shelf.click(id(&shelf, "b"), Mods::CTRL);

    // The press selects c, as in Explorer, and the drag takes it alone.
    let c = id(&shelf, "c");
    shelf.press(c, Mods::NONE);
    let set = shelf.drag(c).unwrap();
    assert_eq!(set.lead, c);
    assert_eq!(set.ids, [c]);
    assert_eq!(file_names(&set.paths), ["c"]);
}

#[test]
fn dragging_a_selected_file_carries_the_whole_selection_in_shelf_order() {
    let mut shelf = Shelf::default();
    keep(&mut shelf, &["a", "b", "c", "d"]);
    shelf.click(id(&shelf, "d"), Mods::NONE);
    shelf.click(id(&shelf, "a"), Mods::CTRL);
    shelf.click(id(&shelf, "b"), Mods::CTRL);

    let b = id(&shelf, "b");
    shelf.press(b, Mods::NONE);
    let set = shelf.drag(b).unwrap();
    assert_eq!(set.lead, b);
    assert_eq!(file_names(&set.paths), ["a", "b", "d"]);
    assert_eq!(set.ids.len(), 3);

    // The drag was not a click: the selection is still whole afterwards.
    shelf.release();
    assert_eq!(shelf.selected_count(), 3);
}

#[test]
fn a_ctrl_drag_of_a_selected_file_keeps_it_selected() {
    let mut shelf = Shelf::default();
    keep(&mut shelf, &["a", "b"]);
    shelf.select_all();
    let a = id(&shelf, "a");
    shelf.press(a, Mods::CTRL);
    assert_eq!(shelf.drag(a).unwrap().ids.len(), 2);
    shelf.release();
    assert!(shelf.is_selected(a));
}

#[test]
fn missing_files_stay_behind_when_dragging() {
    let mut shelf = Shelf::default();
    keep(&mut shelf, &["a", "b", "c"]);
    shelf.refresh(|found| (found != path("b")).then_some(FILE).flatten());
    shelf.select_all();

    let set = shelf.drag(id(&shelf, "a")).unwrap();
    assert_eq!(file_names(&set.paths), ["a", "c"]);
    // A missing file cannot lead a drag either.
    assert_eq!(shelf.drag(id(&shelf, "b")), None);
    let set = shelf.drag_all().unwrap();
    assert_eq!(set.lead, id(&shelf, "a"));
    assert_eq!(file_names(&set.paths), ["a", "c"]);
}

#[test]
fn dragging_everything_ignores_the_selection() {
    let mut shelf = Shelf::default();
    keep(&mut shelf, &["a", "b", "c"]);
    shelf.click(id(&shelf, "b"), Mods::NONE);
    let set = shelf.drag_all().unwrap();
    assert_eq!(file_names(&set.paths), ["a", "b", "c"]);
    assert_eq!(set.lead, id(&shelf, "a"));
    assert_eq!(shelf.selected_count(), 1);
}

#[test]
fn a_drag_with_nothing_in_it_does_not_start() {
    let mut shelf = Shelf::default();
    assert_eq!(shelf.drag_all(), None);
    keep(&mut shelf, &["a"]);
    let a = id(&shelf, "a");
    shelf.refresh(|_| None);
    assert_eq!(shelf.drag_all(), None);
    assert_eq!(shelf.drag(a), None);
    shelf.remove(&[a]);
    assert_eq!(shelf.drag(a), None);
}
