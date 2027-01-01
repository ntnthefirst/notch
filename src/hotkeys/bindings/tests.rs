use super::*;
use crate::hotkeys::fake::{Call, FakeHotkeys};
use crate::settings::shortcut::Layout;

const ACCESS_DENIED: u32 = 5;

fn shortcut(text: &str) -> Shortcut {
    Shortcut::parse(text).unwrap()
}

fn settings(toggle: &str, clipboard: &str) -> Shortcuts {
    Shortcuts {
        toggle: Some(shortcut(toggle)),
        clipboard: Some(shortcut(clipboard)),
    }
}

fn bindings() -> (FakeHotkeys, Bindings) {
    let table = FakeHotkeys::new();
    let bindings = Bindings::new(Box::new(table.clone()));
    (table, bindings)
}

fn states(report: &[Binding]) -> Vec<State> {
    report.iter().map(|binding| binding.state).collect()
}

#[test]
fn nothing_is_registered_before_the_settings_are_applied() {
    let (table, bindings) = bindings();
    assert!(table.calls().is_empty());
    assert!(!bindings.is_active(Action::Toggle));
}

#[test]
fn the_default_shortcuts_are_registered_and_reported() {
    let (table, mut bindings) = bindings();
    let report = bindings.apply(&Shortcuts::default());

    assert_eq!(
        table.registered(),
        [
            (Action::Toggle, Shortcut::TOGGLE),
            (Action::OpenClipboard, Shortcut::CLIPBOARD)
        ]
    );
    assert_eq!(states(&report), [State::Active, State::Active]);
    assert_eq!(report[0].action, Action::Toggle);
    assert_eq!(report[1].shortcut, Shortcut::CLIPBOARD);
    assert!(bindings.is_active(Action::Toggle));
    assert!(bindings.is_active(Action::OpenClipboard));
    assert!(
        report
            .iter()
            .all(|binding| binding.problem(Lang::Nl).is_none())
    );
}

#[test]
fn applying_the_same_settings_again_touches_nothing() {
    let (table, mut bindings) = bindings();
    bindings.apply(&Shortcuts::default());
    let before = table.calls().len();

    let report = bindings.apply(&Shortcuts::default());

    assert_eq!(table.calls().len(), before);
    assert_eq!(states(&report), [State::Active, State::Active]);
}

#[test]
fn a_changed_shortcut_is_replaced_at_once_and_the_other_is_left() {
    let (table, mut bindings) = bindings();
    bindings.apply(&Shortcuts::default());
    let before = table.calls().len();

    let report = bindings.apply(&settings("Ctrl+Alt+J", "Ctrl+Alt+V"));

    assert_eq!(
        table.calls()[before..],
        [
            Call::Unregister(Action::Toggle),
            Call::Register(Action::Toggle, shortcut("Ctrl+Alt+J"))
        ]
    );
    assert_eq!(states(&report), [State::Active, State::Active]);
    assert!(
        table
            .registered()
            .contains(&(Action::Toggle, shortcut("Ctrl+Alt+J")))
    );
    assert!(
        !table
            .registered()
            .contains(&(Action::Toggle, Shortcut::TOGGLE))
    );
}

#[test]
fn a_shortcut_another_program_holds_is_reported_as_taken() {
    let (table, mut bindings) = bindings();
    table.take(Shortcut::TOGGLE);

    let report = bindings.apply(&Shortcuts::default());

    assert_eq!(states(&report), [State::Taken, State::Active]);
    assert!(!bindings.is_active(Action::Toggle));
    assert!(bindings.is_active(Action::OpenClipboard));
    assert_eq!(
        report[0].problem(Lang::Nl).as_deref(),
        Some("Een ander programma gebruikt deze sneltoets al: Ctrl+Alt+N")
    );
    assert_eq!(
        report[0].problem(Lang::En).as_deref(),
        Some("Another program already uses this shortcut: Ctrl+Alt+N")
    );
}

#[test]
fn a_taken_shortcut_is_tried_again_and_works_once_it_is_free() {
    let (table, mut bindings) = bindings();
    table.take(Shortcut::TOGGLE);
    bindings.apply(&Shortcuts::default());
    assert_eq!(
        states(&bindings.apply(&Shortcuts::default()))[0],
        State::Taken
    );

    table.free(Shortcut::TOGGLE);
    let report = bindings.apply(&Shortcuts::default());

    assert_eq!(states(&report), [State::Active, State::Active]);
    assert!(bindings.is_active(Action::Toggle));
}

#[test]
fn a_shortcut_that_becomes_taken_loses_the_old_one_too() {
    // The setting changed, so the old combination no longer belongs to
    // the action, whether or not the new one could be claimed.
    let (table, mut bindings) = bindings();
    bindings.apply(&Shortcuts::default());
    table.take(shortcut("Ctrl+Alt+J"));

    let report = bindings.apply(&settings("Ctrl+Alt+J", "Ctrl+Alt+V"));

    assert_eq!(states(&report), [State::Taken, State::Active]);
    assert_eq!(
        table.registered(),
        [(Action::OpenClipboard, Shortcut::CLIPBOARD)]
    );
}

#[test]
fn two_actions_can_swap_their_shortcuts() {
    let (table, mut bindings) = bindings();
    bindings.apply(&Shortcuts::default());

    let report = bindings.apply(&settings("Ctrl+Alt+V", "Ctrl+Alt+N"));

    assert_eq!(states(&report), [State::Active, State::Active]);
    assert_eq!(
        table.registered(),
        [
            (Action::Toggle, Shortcut::CLIPBOARD),
            (Action::OpenClipboard, Shortcut::TOGGLE)
        ]
    );
}

#[test]
fn the_same_shortcut_twice_works_for_the_first_action_only() {
    let (table, mut bindings) = bindings();
    bindings.apply(&Shortcuts::default());

    let report = bindings.apply(&settings("Ctrl+Alt+N", "Ctrl+Alt+N"));

    assert_eq!(states(&report), [State::Active, State::Duplicate]);
    assert_eq!(table.registered(), [(Action::Toggle, Shortcut::TOGGLE)]);
    assert!(!bindings.is_active(Action::OpenClipboard));
    assert_eq!(
        report[1].problem(Lang::Nl).as_deref(),
        Some("Deze sneltoets gebruik je al voor iets anders: Ctrl+Alt+N")
    );

    // Once they differ again, both work.
    let report = bindings.apply(&Shortcuts::default());
    assert_eq!(states(&report), [State::Active, State::Active]);
}

#[test]
fn another_refusal_carries_the_error_code() {
    let (table, mut bindings) = bindings();
    table.refuse_with(Some(ACCESS_DENIED));

    let report = bindings.apply(&Shortcuts::default());

    assert_eq!(states(&report), [State::Refused(5), State::Refused(5)]);
    assert_eq!(
        report[1].problem(Lang::En).as_deref(),
        Some("Windows could not set this shortcut: Ctrl+Alt+V (5)")
    );
}

#[test]
fn the_altgr_warning_comes_with_the_report_whatever_the_state() {
    let (table, mut bindings) = bindings();
    table.take(shortcut("Ctrl+Alt+E"));

    let report = bindings.apply(&settings("Ctrl+Alt+E", "Ctrl+Alt+V"));

    let layouts: Vec<Layout> = report[0].lost.iter().map(|clash| clash.layout).collect();
    assert_eq!(layouts, [Layout::Belgian, Layout::UsInternational]);
    assert_eq!(
        report[0].warning(Lang::Nl).as_deref(),
        Some(
            "Ctrl+Alt is hetzelfde als AltGr. Met deze sneltoets kun je dit niet meer \
             typen: € (Belgisch AZERTY), é (VS internationaal)"
        )
    );
    // Ctrl+Alt+V types nothing on either layout.
    assert!(report[1].lost.is_empty());
    assert_eq!(report[1].warning(Lang::Nl), None);
}

#[test]
fn the_default_toggle_warns_about_the_us_international_layout() {
    let (_, mut bindings) = bindings();
    let report = bindings.apply(&Shortcuts::default());
    assert_eq!(
        report[0].warning(Lang::En).as_deref(),
        Some(
            "Ctrl+Alt is the same as AltGr. With this shortcut you can no longer type: \
             ñ (US International)"
        )
    );
}

#[test]
fn everything_is_given_back_on_release_and_on_drop() {
    let (table, mut bindings) = bindings();
    bindings.apply(&Shortcuts::default());
    bindings.release();
    assert!(table.registered().is_empty());
    assert!(!bindings.is_active(Action::Toggle));
    // Releasing twice asks Windows for nothing more.
    let calls = table.calls().len();
    bindings.release();
    assert_eq!(table.calls().len(), calls);

    bindings.apply(&Shortcuts::default());
    assert_eq!(table.registered().len(), 2);
    drop(bindings);
    assert!(table.registered().is_empty());
}

#[test]
fn an_action_without_a_shortcut_claims_nothing_and_gives_the_old_one_back() {
    let (table, mut bindings) = bindings();
    bindings.apply(&Shortcuts::default());
    let mut without = Shortcuts {
        clipboard: None,
        ..Shortcuts::default()
    };
    let report = bindings.apply(&without);
    assert_eq!(report.len(), 1);
    assert_eq!(table.registered(), [(Action::Toggle, Shortcut::TOGGLE)]);
    assert!(!bindings.is_active(Action::OpenClipboard));
    // Two without one do not count as the same shortcut.
    without.toggle = None;
    assert!(bindings.apply(&without).is_empty());
    assert!(table.registered().is_empty());
}
