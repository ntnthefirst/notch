//! Keeping files, across a restart, and never touching them.

use super::*;
use crate::pages::tray::ids::{REMOVE, tile_id};
use crate::shelf::carry::fake::FakeCarry;

#[test]
fn what_is_kept_is_there_after_a_restart() {
    let offscreen = Offscreen::new().unwrap();
    let mut rig = Rig::new(&offscreen);
    assert!(rig.names().is_empty());
    let files = vec![rig.file("a.txt"), rig.file("b.png")];
    assert!(!rig.app.take(Action::Keep(files)));
    rig.until(|app| !app.model().unwrap().shelf.is_empty());
    assert_eq!(rig.names(), ["a.txt", "b.png"]);

    // Closing finishes the save.
    let Rig { app, dir, .. } = rig;
    drop(app);
    let rig = Rig::on(&offscreen, dir);
    assert_eq!(rig.names(), ["a.txt", "b.png"]);
}

#[test]
fn taking_a_file_off_the_list_leaves_the_file() {
    let offscreen = Offscreen::new().unwrap();
    let mut rig = Rig::new(&offscreen);
    let files = vec![rig.file("a.txt"), rig.file("b.txt")];
    rig.app.take(Action::Keep(files.clone()));
    rig.until(|app| !app.model().unwrap().shelf.is_empty());
    rig.frame();
    let first = rig.app.model().unwrap().shelf.items()[0].id;
    rig.click(tile_id(first));
    rig.click(REMOVE);
    assert_eq!(rig.names(), ["b.txt"]);
    assert!(files.iter().all(|file| file.is_file()));
}

#[test]
fn a_file_that_is_gone_is_marked_when_the_page_shows_again() {
    let offscreen = Offscreen::new().unwrap();
    let mut rig = Rig::new(&offscreen);
    let file = rig.file("a.txt");
    rig.app.take(Action::Keep(vec![file.clone()]));
    rig.until(|app| !app.model().unwrap().shelf.is_empty());
    rig.hide();
    fs::remove_file(&file).unwrap();
    rig.host.open(Some(PageId::Tray));
    rig.frame();
    rig.until(|app| app.model().unwrap().shelf.items()[0].missing);
}

#[test]
fn a_file_that_does_not_open_says_so() {
    let offscreen = Offscreen::new().unwrap();
    let mut rig = Rig::new(&offscreen);
    let file = rig.file("a.txt");
    rig.app.carry_out(TrayEffect::Open(file.clone()), rig.now);
    rig.until(|_| true);
    let failure = crate::notifications::OpenError::NotFound;
    rig.opener.fail_with(Some(failure));
    rig.app.carry_out(TrayEffect::Open(file), rig.now);
    rig.until(|app| app.model().unwrap().problem.is_some());
    let problem = rig.app.model().unwrap().problem;
    assert_eq!(problem, Some(Text::FileNotFound.get(Lang::Nl)));
    // The next thing the user does clears it.
    rig.app.carry_out(TrayEffect::PickAll, rig.now);
    assert!(rig.app.model().unwrap().problem.is_none());
}

#[test]
fn a_list_that_cannot_be_read_is_never_written_over() {
    let offscreen = Offscreen::new().unwrap();
    let dir = TestDir::new("tray-unreadable");
    // A folder in the place of the file cannot be read as one.
    let list = dir.data_dir().path(store::FILE_NAME).unwrap();
    fs::create_dir_all(&list).unwrap();
    let mut rig = Rig::on(&offscreen, dir);
    assert!(rig.app.model().unwrap().problem.is_some());
    let file = rig.file("a.txt");
    rig.app.take(Action::Keep(vec![file]));
    rig.until(|app| !app.model().unwrap().shelf.is_empty());
    let sentence = store::save_failed_sentence(Lang::Nl);
    assert_eq!(rig.app.model().unwrap().problem, Some(sentence));
    assert!(list.is_dir());
}

#[test]
fn a_drag_out_carries_the_files_and_says_when_it_failed() {
    let offscreen = Offscreen::new().unwrap();
    let mut rig = Rig::new(&offscreen);
    let port = FakeCarry::new();
    let carried = Carried {
        files: vec![rig.file("a.txt")],
        picture: Pixels::new(1, 1, vec![0; 4]).map(Arc::new),
    };
    port.end_with(DragEnd::Copied);
    rig.app.dragged_out(carry(&port, &carried));
    assert!(rig.app.model().unwrap().problem.is_none());
    port.end_with(DragEnd::Failed);
    rig.app.dragged_out(carry(&port, &carried));
    assert!(rig.app.model().unwrap().problem.is_some());
    assert_eq!(port.carried(), [carried.files.clone(), carried.files]);
}

#[test]
fn pictures_are_made_for_the_page_and_let_go_of_after_it() {
    let offscreen = Offscreen::new().unwrap();
    let mut rig = Rig::new(&offscreen);
    let file = rig.file("a.png");
    rig.app.take(Action::Keep(vec![file.clone()]));
    rig.until(|app| !app.model().unwrap().shelf.is_empty());
    rig.frame();
    let has = |app: &TrayApp| app.album.kept_bytes() > 0;
    rig.until(has);
    rig.hide();
    assert!(!has(&rig.app));
}
