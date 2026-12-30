use super::*;
use crate::clipboard::privacy::{Decision, decide};

fn permit() -> Permit {
    match decide(&Signals::default()) {
        Decision::Record(permit) => permit,
        Decision::Skip(refusal) => panic!("refused: {refusal:?}"),
    }
}

const LIMITS: ReadLimits = ReadLimits {
    max_bytes: 1_000,
    max_pixels: 1_000,
    max_files: 10,
};

#[test]
fn it_says_that_it_is_not_the_clipboard_of_windows() {
    assert_eq!(FakePort::default().backing(), Backing::Scripted);
}

#[test]
fn a_copy_changes_the_number_and_what_a_glance_shows() {
    let mut port = FakePort::default();
    let before = port.sequence();
    assert_ne!(before, 0);
    port.copy(Clip::text("abc").with_rich(RichFormat::Html, b"<i>abc</i>"));
    assert_ne!(port.sequence(), before);

    let mut session = port.open().unwrap();
    let glance = session.glance().unwrap();
    assert!(glance.holds.text && !glance.holds.files && !glance.holds.picture);
    assert!(!glance.own);
    let text = session.text(&permit(), &LIMITS).unwrap();
    assert_eq!(text.plain, "abc");
    assert_eq!(text.rich.len(), 1);
}

#[test]
fn the_clipboard_is_closed_when_the_session_goes() {
    let mut port = FakePort::default();
    let look = port.clone();
    let session = port.open().unwrap();
    assert!(look.is_open());
    drop(session);
    assert!(!look.is_open());
    assert_eq!(look.take_events(), [Event::Opened, Event::Closed]);
}

#[test]
fn a_held_clipboard_is_busy_for_as_often_as_scripted() {
    let mut port = FakePort::default();
    port.hold_busy(2);
    assert!(matches!(port.open().err(), Some(ReadError::Busy)));
    assert_eq!(port.write(&[Form::Text("x")]), Err(PasteError::Busy));
    assert!(port.open().is_ok());
    assert_eq!(
        port.take_events(),
        [Event::Busy, Event::Busy, Event::Opened, Event::Closed]
    );
}

#[test]
fn listening_lasts_as_long_as_the_subscription() {
    let mut port = FakePort::default();
    assert!(!port.is_listening());
    let subscription = port.subscribe().ok();
    assert!(port.is_listening());
    drop(subscription);
    assert!(!port.is_listening());
    assert_eq!(port.take_events(), [Event::Subscribed, Event::Unsubscribed]);
}

#[test]
fn a_write_shows_as_the_apps_own_and_is_kept_to_look_at() {
    let mut port = FakePort::default();
    port.copy(Clip::text("van een ander"));
    let before = port.sequence();
    port.write(&[Form::Html(b"<b>x</b>"), Form::Text("x")])
        .unwrap();
    assert_ne!(port.sequence(), before);
    assert_eq!(
        port.written(),
        [vec![
            Written::Html(b"<b>x</b>".to_vec()),
            Written::Text("x".to_owned())
        ]]
    );
    let glance = port.open().unwrap().glance().unwrap();
    assert!(glance.own);
}

#[test]
fn a_paste_is_only_noted() {
    let mut port = FakePort::default();
    port.set_focused(Some(PasteTarget(42)));
    assert_eq!(port.focused(), Some(PasteTarget(42)));
    port.paste(PasteTarget(42)).unwrap();
    assert_eq!(port.take_events(), [Event::Pasted(PasteTarget(42))]);
    port.fail_pastes(PasteError::NotPasted);
    assert_eq!(port.paste(PasteTarget(42)), Err(PasteError::NotPasted));
    assert!(port.take_events().is_empty());
}

#[test]
fn scripted_failures_come_back_where_they_were_planned() {
    let mut port = FakePort::default();
    port.copy(Clip {
        glance_error: Some(ReadError::Failed(5)),
        ..Clip::text("x")
    });
    assert_eq!(port.open().unwrap().glance(), Err(ReadError::Failed(5)));
    port.copy(Clip {
        read_error: Some(ReadError::TooLarge),
        ..Clip::text("x")
    });
    let mut session = port.open().unwrap();
    assert!(session.glance().is_ok());
    assert_eq!(
        session.text(&permit(), &LIMITS).err(),
        Some(ReadError::TooLarge)
    );
}

#[test]
fn debug_output_of_a_write_never_shows_content() {
    let shown = format!("{:?}", Written::Text("geheim".to_owned()));
    assert_eq!(shown, "Text(6 bytes)");
}
