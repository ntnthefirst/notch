//! The keyboard on the panel: where it goes when a page makes way for
//! another, which keys turn pages, and when the panel wants it at all.

use super::*;
use crate::edit::{Editor, Mode};
use crate::pages::TextEdit;

#[test]
fn keys_nobody_used_turn_pages_and_close_the_panel() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, PageId::Home);
    assert!(bench.key(Key::Left).is_empty());
    assert_eq!(bench.host.current(), Some(PageId::Home));
    bench.key(Key::Right);
    bench.settle();
    assert_eq!(bench.host.current(), Some(PageId::Calendar));
    assert_eq!(bench.key(Key::Escape), [Effect::Close]);
}

#[test]
fn ctrl_tab_turns_pages_from_anywhere_and_goes_around() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, PageId::Notes);
    assert_eq!(bench.focused(), Some(FIELD));
    bench.press(ctrl(Key::Tab));
    assert_eq!(bench.host.current(), Some(PageId::Home));
    bench.press(ctrl(Key::BackTab));
    assert_eq!(bench.host.current(), Some(PageId::Notes));
    bench.press(ctrl(Key::Tab).shift());
    assert_eq!(bench.host.current(), Some(PageId::Calendar));
}

#[test]
fn a_text_field_keeps_the_arrows_for_itself() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, PageId::Notes);
    bench.enter("ab");
    bench.key(Key::Left);
    bench.key(Key::Left);
    bench.key(Key::Left);
    bench.settle();
    assert_eq!(bench.host.current(), Some(PageId::Notes));
    assert_eq!(probe::typed(&bench), 2);
}

#[test]
fn the_field_talks_to_the_clipboard_through_the_app() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, PageId::Notes);
    assert_eq!(bench.press(ctrl(Key::V)), [Effect::PasteText]);
    paste(&mut bench, "melk");
    bench.draw();
    assert_eq!(probe::typed(&bench), 4);
    bench.press(ctrl(Key::A));
    match bench.press(ctrl(Key::X)).as_slice() {
        [Effect::CopyText(text)] => assert_eq!(text.as_str(), "melk"),
        other => panic!("{other:?}"),
    }
    assert_eq!(probe::typed(&bench), 0);
}

#[test]
fn a_text_of_a_model_is_edited_by_the_app_with_the_keys_of_the_field() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, PageId::Notes);
    let mut kept = Editor::with_text(Mode::SingleLine, "melk");
    let mut edit = |edit| bench.host.edit_text(FIELD, &mut kept, edit);
    assert!(edit(TextEdit::Key(ctrl(Key::A))).is_empty());
    assert!(matches!(
        edit(TextEdit::Key(ctrl(Key::C))).as_slice(),
        [Effect::CopyText(text)] if text.as_str() == "melk"
    ));
    assert!(edit(TextEdit::Text(Typing::Char('b'))).is_empty());
    assert_eq!(edit(TextEdit::Key(ctrl(Key::V))), [Effect::PasteText]);
    assert_eq!(kept.text(), "b");
}

#[test]
fn a_page_that_comes_back_has_the_keyboard_where_it_was() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, PageId::Calendar);
    // Past the switcher, onto the second button.
    bench
        .host
        .kit
        .interaction_mut()
        .set_focus(Some(CLOSE), true);
    bench.draw();
    bench.key(Key::Right);
    bench.settle();
    assert_eq!(bench.host.current(), Some(PageId::Notes));
    assert_eq!(bench.focused(), Some(FIELD), "where the page wants it");
    bench.press(ctrl(Key::BackTab));
    bench.settle();
    assert_eq!(bench.focused(), Some(CLOSE), "where it was left");
    // A page that says nothing about it has it on its tab.
    bench.press(ctrl(Key::BackTab));
    bench.settle();
    assert_eq!(bench.focused(), Some(tab(PageId::Home)));
}

#[test]
fn the_keyboard_stays_on_the_switcher_while_the_user_walks_along_it() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, PageId::Home);
    bench.key(Key::Tab);
    assert_eq!(bench.focused(), Some(tab(PageId::Home)));
    bench.key(Key::Right);
    bench.settle();
    assert_eq!(bench.host.current(), Some(PageId::Calendar));
    assert_eq!(bench.focused(), Some(tab(PageId::Calendar)));
}

#[test]
fn the_panel_wants_the_keyboard_only_while_it_has_a_use_for_it() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, PageId::Calendar);
    assert!(!bench.wants().has(Want::Keyboard));
    // A click on a button leaves the app in front in peace.
    bench.click(CLOSE);
    assert!(!bench.wants().has(Want::Keyboard));
    // A page to type on takes it at once, and gives it back.
    bench.click(tab(PageId::Notes));
    bench.settle();
    assert!(bench.wants().has(Want::Keyboard));
    assert!(bench.host.caret_rect().is_some());
    bench.click(tab(PageId::Home));
    bench.settle();
    assert!(!bench.wants().has(Want::Keyboard));
    assert!(bench.host.caret_rect().is_none());
}

#[test]
fn another_app_that_takes_the_keyboard_keeps_it_until_the_panel_is_touched() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, PageId::Notes);
    bench.act(Input::Blur);
    bench.draw();
    assert!(!bench.wants().has(Want::Keyboard));
    bench.click(FIELD);
    assert!(bench.wants().has(Want::Keyboard));
    assert_eq!(bench.focused(), Some(FIELD));
}
