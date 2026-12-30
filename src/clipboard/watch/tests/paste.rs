use super::*;
use crate::clipboard::item::RichFormat;
use crate::clipboard::paste::PasteMode;
use crate::clipboard::port::fake::Written;

const NOTEPAD: PasteTarget = PasteTarget(0x1_0a2c);

fn formatted() -> Clip {
    Clip::text("vet")
        .with_rich(RichFormat::Html, b"<b>vet</b>")
        .with_rich(RichFormat::Rtf, b"{\\rtf1 \\b vet}")
}

/// A watch that holds one item, and a port with a clean record.
fn holding(clip: Clip) -> (Watch, FakePort, ItemId) {
    let (mut watch, mut port) = (Watch::default(), FakePort::default());
    let id = recorded(copy(&mut watch, &mut port, clip));
    port.take_events();
    (watch, port, id)
}

#[test]
fn a_paste_writes_the_item_richest_first_and_then_sends_the_keys() {
    let (watch, mut port, id) = holding(formatted());
    port.set_focused(Some(NOTEPAD));
    let target = port.focused().unwrap();
    assert_eq!(watch.paste(&mut port, id, PasteMode::Rich, target), Ok(()));
    assert_eq!(
        port.written(),
        [vec![
            Written::Html(b"<b>vet</b>".to_vec()),
            Written::Rtf(b"{\\rtf1 \\b vet}".to_vec()),
            Written::Text("vet".to_owned()),
        ]]
    );
    // Written first, keys after: the window must find the item there.
    assert_eq!(
        port.take_events(),
        [Event::Wrote(3), Event::Pasted(NOTEPAD)]
    );
}

#[test]
fn a_plain_paste_writes_the_words_only() {
    let (watch, mut port, id) = holding(formatted());
    watch
        .paste(&mut port, id, PasteMode::PlainText, NOTEPAD)
        .unwrap();
    assert_eq!(port.written(), [vec![Written::Text("vet".to_owned())]]);
}

#[test]
fn a_picture_is_written_as_the_file_that_was_kept() {
    let (watch, mut port, id) = holding(Clip::picture(picture(0x77, 120)));
    for mode in [PasteMode::Rich, PasteMode::PlainText] {
        watch.paste(&mut port, id, mode, NOTEPAD).unwrap();
    }
    let file = Written::Png(picture(0x77, 120).png);
    assert_eq!(port.written(), [vec![file.clone()], vec![file]]);
}

#[test]
fn files_are_written_as_files_or_as_their_paths() {
    let paths = [r"C:\werk\a.txt", r"C:\werk\b.txt"];
    let (watch, mut port, id) = holding(Clip::files(&paths));
    watch
        .paste(&mut port, id, PasteMode::Rich, NOTEPAD)
        .unwrap();
    watch
        .paste(&mut port, id, PasteMode::PlainText, NOTEPAD)
        .unwrap();
    assert_eq!(
        port.written(),
        [
            vec![Written::Files(paths.iter().map(PathBuf::from).collect())],
            vec![Written::Text(
                "C:\\werk\\a.txt\r\nC:\\werk\\b.txt".to_owned()
            )],
        ]
    );
}

#[test]
fn copying_back_sends_no_keys() {
    let (watch, mut port, id) = holding(Clip::text("alleen kopiëren"));
    assert_eq!(watch.copy(&mut port, id, PasteMode::Rich), Ok(()));
    assert_eq!(port.take_events(), [Event::Wrote(1)]);
}

#[test]
fn a_busy_clipboard_sends_no_keys() {
    let (watch, mut port, id) = holding(Clip::text("x"));
    port.hold_busy(1);
    let outcome = watch.paste(&mut port, id, PasteMode::Rich, NOTEPAD);
    assert_eq!(outcome, Err(PasteError::Busy));
    assert!(port.written().is_empty());
    // Without the item on the clipboard, the keys would paste whatever
    // else was there.
    assert_eq!(port.take_events(), [Event::Busy]);
}

#[test]
fn an_item_that_is_gone_writes_nothing_and_sends_no_keys() {
    let (mut watch, mut port, id) = holding(Clip::text("x"));
    assert!(watch.delete(id));
    let outcome = watch.paste(&mut port, id, PasteMode::Rich, NOTEPAD);
    assert_eq!(outcome, Err(PasteError::ItemGone));
    assert!(port.take_events().is_empty());
}

#[test]
fn keys_that_cannot_be_sent_leave_the_item_on_the_clipboard() {
    let (watch, mut port, id) = holding(Clip::text("x"));
    port.fail_pastes(PasteError::NotPasted);
    let outcome = watch.paste(&mut port, id, PasteMode::Rich, NOTEPAD);
    assert_eq!(outcome, Err(PasteError::NotPasted));
    assert_eq!(port.written().len(), 1);
    assert_eq!(port.take_events(), [Event::Wrote(1)]);
}

#[test]
fn a_pasted_item_stays_where_it_was() {
    let (mut watch, mut port) = (Watch::default(), FakePort::default());
    let old = recorded(copy(&mut watch, &mut port, Clip::text("oud")));
    recorded(copy(&mut watch, &mut port, Clip::text("nieuw")));
    watch
        .paste(&mut port, old, PasteMode::Rich, NOTEPAD)
        .unwrap();
    assert_eq!(watch.on_change(&mut port, at(300)), Outcome::Own);
    assert_eq!(texts(&watch), ["nieuw", "oud"]);
}

#[test]
fn the_window_asked_for_is_the_window_that_gets_the_keys() {
    let (watch, mut port, id) = holding(Clip::text("x"));
    for window in [PasteTarget(1), PasteTarget(-5), NOTEPAD] {
        watch.paste(&mut port, id, PasteMode::Rich, window).unwrap();
        assert_eq!(port.take_events().last(), Some(&Event::Pasted(window)));
    }
}
