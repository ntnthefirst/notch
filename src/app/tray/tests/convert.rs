//! From files to what is made of them. The program that zips is a fake
//! that writes a file, as the real one would.

use super::*;
use crate::pages::tray::ids::{BACK, KEEP, choice_id};
use crate::pages::tray::model::{Note as PageNote, Stage};

fn is_choosing(app: &TrayApp) -> bool {
    let stage = app.model().unwrap().conversion.stage;
    matches!(stage, Stage::Choosing { .. })
}

fn is_done(app: &TrayApp) -> bool {
    matches!(app.model().unwrap().conversion.stage, Stage::Done { .. })
}

/// A rig with two text files that wait for a choice.
fn choosing(offscreen: &Offscreen) -> Rig<'_> {
    let mut rig = Rig::new(offscreen);
    let files = vec![rig.file("a.txt"), rig.file("b.txt")];
    assert!(rig.app.take(Action::Convert(files)));
    assert_eq!(rig.view(), View::Convert);
    rig.until(is_choosing);
    rig.frame();
    rig
}

#[test]
fn a_choice_makes_a_new_file_beside_the_originals() {
    let offscreen = Offscreen::new().unwrap();
    let mut rig = choosing(&offscreen);
    rig.click(choice_id(Target::Zip));
    rig.until(is_done);
    rig.frame();
    assert_eq!(rig.children.asked().len(), 1);
    let names = rig.dir.file_names();
    for name in ["a.txt", "b.txt"] {
        assert_eq!(
            fs::read(rig.dir.path().join(name)).unwrap(),
            name.as_bytes()
        );
    }
    assert!(names.iter().any(|name| name.ends_with(".zip")));
    // The user looked at it, so nothing else has to tell.
    assert!(rig.app.model().unwrap().finished.is_none());

    rig.click(KEEP);
    assert_eq!(rig.view(), View::Shelf);
    rig.until(|app| !app.model().unwrap().shelf.is_empty());
    assert!(rig.names()[0].ends_with(".zip"));
}

#[test]
fn the_format_that_was_picked_is_remembered() {
    let offscreen = Offscreen::new().unwrap();
    let mut rig = choosing(&offscreen);
    rig.click(choice_id(Target::Zip));
    let used = rig.app.formats_used();
    assert_eq!(used.len(), 1);
    assert_eq!(used[0].name, Target::Zip.key());
    assert!(!rig.counters.borrow().is_empty());
}

#[test]
fn what_ends_behind_the_back_of_the_user_is_told_until_it_is_seen() {
    let offscreen = Offscreen::new().unwrap();
    let mut rig = choosing(&offscreen);
    rig.click(choice_id(Target::Zip));
    rig.hide();
    rig.until(is_done);
    let finished = rig.app.model().unwrap().finished.unwrap();
    assert!(!finished.failed);
    assert_eq!((finished.files, finished.at_ms), (1, rig.now.ms));

    rig.host.open(Some(PageId::Tray));
    rig.frame();
    assert_eq!(rig.view(), View::Convert);
    assert!(rig.app.model().unwrap().finished.is_none());
    rig.click(BACK);
    assert_eq!(rig.view(), View::Shelf);
}

#[test]
fn an_old_result_makes_room_for_the_files() {
    let offscreen = Offscreen::new().unwrap();
    let mut rig = choosing(&offscreen);
    rig.click(choice_id(Target::Zip));
    rig.until(is_done);
    rig.hide();
    rig.now.ms += crate::theme::smart::JOB_EXPIRY_MS + 1;
    rig.host.open(Some(PageId::Tray));
    rig.frame();
    assert_eq!(rig.view(), View::Shelf);
}

#[test]
fn a_failure_says_why_and_leaves_nothing_behind() {
    let offscreen = Offscreen::new().unwrap();
    let mut rig = choosing(&offscreen);
    let before = rig.dir.file_names();
    rig.children.plays(|_| Ok(crate::children::fake::ended(1)));
    rig.click(choice_id(Target::Zip));
    rig.until(is_choosing);
    match rig.app.model().unwrap().conversion.stage {
        Stage::Choosing {
            targets,
            note: Some(PageNote::Failed(_)),
        } => assert!(!targets.is_empty()),
        _ => panic!("no reason"),
    }
    assert_eq!(rig.dir.file_names(), before);
}

#[test]
fn a_cancelled_conversion_is_no_news() {
    let offscreen = Offscreen::new().unwrap();
    let mut rig = choosing(&offscreen);
    let (go, wait) = mpsc::channel::<()>();
    rig.children.plays(move |_| {
        let _ = wait.recv_timeout(PATIENCE);
        Err(crate::children::Failure::Cancelled)
    });
    rig.click(choice_id(Target::Zip));
    // Other files have to wait for the one that runs.
    let other = rig.file("c.txt");
    assert!(rig.app.take(Action::Convert(vec![other])));
    assert!(rig.app.converting.is_running());
    let busy = Text::ConvertStillBusy.get(Lang::Nl);
    assert_eq!(rig.app.model().unwrap().problem, Some(busy));

    rig.app.carry_out(TrayEffect::Cancel, rig.now);
    drop(go);
    rig.until(is_choosing);
    let model = rig.app.model().unwrap();
    assert!(model.finished.is_none());
    assert!(matches!(
        model.conversion.stage,
        Stage::Choosing { note: None, .. }
    ));
}
