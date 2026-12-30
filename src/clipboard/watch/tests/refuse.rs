use super::*;
use crate::clipboard::item::RichFormat;
use crate::clipboard::paste::PasteMode;
use crate::clipboard::privacy::{HistoryFlag, Signals};

/// A copy that holds every kind of content at once, so that a refusal
/// has everything to leave alone.
fn secret(signals: Signals) -> Clip {
    Clip {
        files: Some(vec![PathBuf::from(r"C:\geheim.kdbx")]),
        picture: Some(picture(0x5ec, 50)),
        ..Clip::text("geheim-wachtwoord")
            .with_rich(RichFormat::Html, b"<i>geheim-wachtwoord</i>")
            .with_signals(signals)
            .from_app("wachtwoorden.exe")
    }
}

fn refusals() -> [(Signals, Refusal); 5] {
    let flag = |history_flag| Signals {
        history_flag,
        ..Signals::default()
    };
    [
        (
            Signals {
                exclude_from_monitors: true,
                ..Signals::default()
            },
            Refusal::ExcludedFromMonitors,
        ),
        (
            Signals {
                viewer_ignore: true,
                ..Signals::default()
            },
            Refusal::ViewerIgnore,
        ),
        (flag(HistoryFlag::Value(0)), Refusal::HistoryDeclined),
        (flag(HistoryFlag::Value(2)), Refusal::HistoryUnclear),
        (flag(HistoryFlag::Unreadable), Refusal::HistoryUnclear),
    ]
}

#[test]
fn every_privacy_refusal_reads_nothing_and_keeps_nothing() {
    for (signals, refusal) in refusals() {
        let (mut watch, mut port) = (Watch::default(), FakePort::default());
        let outcome = copy(&mut watch, &mut port, secret(signals));
        assert_eq!(outcome, Outcome::Refused(refusal));
        // Opened, looked at the formats, closed. Not one read of content
        // and no picture developed.
        assert_eq!(port.take_events(), LOOK_ONLY, "{refusal:?}");
        assert!(watch.history().is_empty(), "{refusal:?}");
        assert!(watch.pictures().is_empty(), "{refusal:?}");
        let shown = format!("{watch:?} {outcome:?}");
        assert!(!shown.contains("geheim"), "{shown}");
    }
}

#[test]
fn every_signal_together_is_still_a_refusal() {
    let (mut watch, mut port) = (Watch::default(), FakePort::default());
    let all = Signals {
        exclude_from_monitors: true,
        history_flag: HistoryFlag::Value(1),
        viewer_ignore: true,
    };
    assert!(matches!(
        copy(&mut watch, &mut port, secret(all)),
        Outcome::Refused(_)
    ));
    assert!(watch.history().is_empty());
}

#[test]
fn a_refused_change_is_not_looked_at_again() {
    let (mut watch, mut port) = (Watch::default(), FakePort::default());
    let (signals, _) = refusals()[0];
    copy(&mut watch, &mut port, secret(signals));
    port.take_events();
    assert_eq!(watch.on_change(&mut port, at(101)), Outcome::Seen);
    assert!(port.take_events().is_empty());
}

#[test]
fn a_refusal_leaves_what_was_kept_and_the_next_copy_is_recorded() {
    let (mut watch, mut port) = (Watch::default(), FakePort::default());
    recorded(copy(&mut watch, &mut port, Clip::text("voor")));
    for (signals, refusal) in refusals() {
        let outcome = copy(&mut watch, &mut port, secret(signals));
        assert_eq!(outcome, Outcome::Refused(refusal));
    }
    recorded(copy(&mut watch, &mut port, Clip::text("na")));
    assert_eq!(texts(&watch), ["na", "voor"]);
}

#[test]
fn a_copy_that_asks_to_be_kept_is_kept() {
    let (mut watch, mut port) = (Watch::default(), FakePort::default());
    let asked = Signals {
        history_flag: HistoryFlag::Value(1),
        ..Signals::default()
    };
    recorded(copy(
        &mut watch,
        &mut port,
        Clip::text("mag").with_signals(asked),
    ));
    assert_eq!(texts(&watch), ["mag"]);
}

#[test]
fn the_apps_own_write_is_not_recorded_again() {
    let (mut watch, mut port) = (Watch::default(), FakePort::default());
    let old = recorded(copy(&mut watch, &mut port, Clip::text("oud")));
    recorded(copy(&mut watch, &mut port, Clip::text("nieuw")));
    port.take_events();

    watch.copy(&mut port, old, PasteMode::Rich).unwrap();
    assert_eq!(watch.on_change(&mut port, at(200)), Outcome::Own);
    assert_eq!(
        port.take_events(),
        [
            Event::Wrote(1),
            Event::Opened,
            Event::Glanced,
            Event::Closed
        ]
    );
    // Nothing moved, nothing was added and no time changed.
    assert_eq!(texts(&watch), ["nieuw", "oud"]);
    assert_eq!(watch.history().get(old).map(Item::copied_at), Some(at(100)));
    assert_eq!(watch.on_change(&mut port, at(201)), Outcome::Seen);
}

#[test]
fn a_copy_by_another_program_after_an_own_write_is_recorded() {
    let (mut watch, mut port) = (Watch::default(), FakePort::default());
    let id = recorded(copy(&mut watch, &mut port, Clip::text("een")));
    watch.copy(&mut port, id, PasteMode::Rich).unwrap();
    assert_eq!(watch.on_change(&mut port, at(200)), Outcome::Own);
    recorded(copy(&mut watch, &mut port, Clip::text("twee")));
    assert_eq!(texts(&watch), ["twee", "een"]);
}
