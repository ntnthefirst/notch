//! The PDF of the document that is open in Office. The Office of this PC
//! has no part in it: the file that the fake names is not there, so a
//! conversion ends before any program is started.

use super::*;
use crate::pages::tray::model::{Note as PageNote, Stage};

const WITH_OFFICE: fn() -> Abilities = || Abilities {
    text_pdf: true,
    ..Abilities::default()
};

fn stage_is(app: &TrayApp, is: fn(&Stage<'_>) -> bool) -> bool {
    is(&app.model().unwrap().conversion.stage)
}

#[test]
fn a_press_asks_for_the_document_and_converts_it_at_once() {
    let offscreen = Offscreen::new().unwrap();
    let mut rig = Rig::new(&offscreen);
    rig.app.abilities = WITH_OFFICE;
    rig.document.put(Ok(rig.dir.path().join("weg.docx")));
    assert!(rig.document.asked().is_empty());

    let press = TrayEffect::SaveOpenDocument(Program::Word);
    rig.carry_out(vec![Effect::Tray(press)]);
    assert_eq!(rig.view(), View::Convert);
    rig.until(|app| {
        stage_is(app, |stage| {
            let failed = Some(PageNote::Failed(Text::ConvertCannotRead));
            matches!(stage, Stage::Choosing { note, .. } if *note == failed)
        })
    });
    assert_eq!(rig.document.asked(), [Program::Word]);
    // The format counts as picked, and nothing was left behind.
    assert_eq!(rig.app.formats_used()[0].name, Target::DocumentPdf.key());
    assert!(!rig.dir.file_names().iter().any(|n| n.ends_with(".pdf")));
}

#[test]
fn without_a_saved_document_the_tray_says_why() {
    let offscreen = Offscreen::new().unwrap();
    let mut rig = Rig::new(&offscreen);
    for why in [NoDocument::NotFound, NoDocument::NotSaved] {
        rig.document.put(Err(why));
        let press = TrayEffect::SaveOpenDocument(Program::Excel);
        rig.carry_out(vec![Effect::Tray(press)]);
        rig.until(|app| app.model().unwrap().problem.is_some());
        let model = rig.app.model().unwrap();
        assert_eq!(model.problem, Some(why.sentence(Lang::Nl)));
        assert_eq!(model.view, View::Shelf);
        assert!(model.finished.is_none());
        rig.frame();
    }
}

#[test]
fn an_answer_that_comes_too_late_is_not_used() {
    let offscreen = Offscreen::new().unwrap();
    let mut rig = Rig::new(&offscreen);
    let file = rig.file("a.txt");
    rig.app.save_open_document(Program::Word);
    assert!(rig.app.take(Action::Convert(vec![file])));
    rig.until(|app| stage_is(app, |stage| matches!(stage, Stage::Choosing { .. })));
    rig.until(|_| true);
    let model = rig.app.model().unwrap();
    assert_eq!(model.problem, None);
    assert_eq!(model.conversion.inputs.len(), 1);
}

#[test]
fn a_file_that_does_not_open_calls_for_the_page_only_out_of_sight() {
    let offscreen = Offscreen::new().unwrap();
    let mut rig = Rig::new(&offscreen);
    rig.app.not_opened("Nee.".to_owned());
    assert!(!rig.app.take_call_for_page());
    rig.hide();
    rig.app.not_opened("Nee.".to_owned());
    assert!(rig.app.take_call_for_page());
    assert!(!rig.app.take_call_for_page());
}
