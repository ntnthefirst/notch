//! What is forgotten, and what is not recorded at all.

use super::*;

#[test]
fn forgetting_under_privacy_takes_the_pinned_items_too() {
    rig("forget", |rig| {
        rig.copy(Clip::text("vast"));
        let id = rig.id(0);
        rig.app.carry_out(ClipEffect::Pin { id, pinned: true });
        assert_eq!(rig.app.pinned(), 1);
        rig.app.carry_out(ClipEffect::ForgetAll);
        assert!(rig.texts().is_empty());
        assert_eq!(rig.app.pinned(), 0);
    });
}

#[test]
fn a_page_that_is_switched_off_records_nothing_and_forgets_what_it_had() {
    rig("page-off", |rig| {
        rig.copy(Clip::text("eerst"));
        let id = rig.id(0);
        rig.app.carry_out(ClipEffect::Pin { id, pinned: true });
        rig.app.allow(false, true);
        assert!(!rig.scripted.is_listening(), "the listener is released");
        assert!(rig.texts().is_empty(), "also what was pinned is gone");
        rig.scripted.take_events();
        rig.copy(Clip::text("geheim"));
        assert_eq!(rig.scripted.take_events(), Vec::new());
        rig.app.allow(true, true);
        assert!(rig.scripted.is_listening());
        assert!(rig.texts().is_empty(), "it starts afresh");
        rig.copy(Clip::text("daarna"));
        assert_eq!(rig.texts(), ["daarna"]);
    });
}

#[test]
fn not_remembering_is_the_same_as_pausing() {
    rig("keep-off", |rig| {
        rig.copy(Clip::text("eerder"));
        rig.app.allow(true, false);
        assert!(!rig.scripted.is_listening());
        assert!(rig.app.lend().unwrap().model().paused);
        rig.scripted.take_events();
        rig.copy(Clip::text("geheim"));
        assert_eq!(rig.scripted.take_events(), Vec::new());
        // What was kept before stays, as with the button.
        assert_eq!(rig.texts(), ["eerder"]);
        rig.app.carry_out(ClipEffect::Pause(false));
        assert!(rig.scripted.is_listening());
        assert!(!rig.app.lend().unwrap().model().paused);
    });
}
