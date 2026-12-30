use super::view::keep_in_view;
use super::*;
use crate::geometry::Size;
use crate::render::Fade;
use crate::render::text::Typesetter;
use crate::theme::kit::FIELD_FADE;

const ROOM: Size = Size::new(100.0, 20.0);
const LONG: Size = Size::new(300.0, 20.0);

fn caret_at(x: f32) -> Rect {
    Rect::new(x, 0.0, 0.0, 20.0)
}

fn shift_x(shift: f32, caret: f32, text: Size) -> f32 {
    keep_in_view(Point::new(shift, 0.0), caret_at(caret), text, ROOM, false).x
}

#[test]
fn text_that_fits_is_never_moved() {
    let short = Size::new(60.0, 20.0);
    assert_eq!(shift_x(0.0, 60.0, short), 0.0);
    assert_eq!(shift_x(40.0, 10.0, short), 0.0);
}

#[test]
fn the_text_moves_only_when_the_caret_would_leave_the_field() {
    // In view: stays as it was.
    assert_eq!(shift_x(50.0, 80.0, LONG), 50.0);
    // Past the right edge: just far enough to show it.
    assert_eq!(shift_x(50.0, 200.0, LONG), 200.0 + CARET - 100.0);
    // Before the left edge: the caret is the new left edge.
    assert_eq!(shift_x(50.0, 20.0, LONG), 20.0);
}

#[test]
fn at_the_end_of_long_text_the_caret_still_shows() {
    let shift = shift_x(0.0, 300.0, LONG);
    assert_eq!(shift, 300.0 + CARET - 100.0);
    // Deleting text never leaves a hole at the right.
    let shorter = Size::new(150.0, 20.0);
    assert_eq!(shift_x(shift, 150.0, shorter), 150.0 + CARET - 100.0);
}

#[test]
fn several_lines_move_up_and_down_instead() {
    let room = Size::new(100.0, 60.0);
    let text = Size::new(100.0, 200.0);
    let line = |top: f32| Rect::new(10.0, top, 0.0, 20.0);
    let moved =
        |shift: f32, top: f32| keep_in_view(Point::new(0.0, shift), line(top), text, room, true);
    assert_eq!(moved(0.0, 20.0), Point::new(0.0, 0.0));
    assert_eq!(moved(0.0, 100.0), Point::new(0.0, 60.0));
    assert_eq!(moved(60.0, 20.0), Point::new(0.0, 20.0));
    assert_eq!(moved(0.0, 180.0), Point::new(0.0, 140.0));
}

#[test]
fn the_caret_is_on_first_and_then_off_for_as_long() {
    let period = Some(0.5);
    assert_eq!(blink(10.0, 10.0, period), (true, Some(10.5)));
    assert_eq!(blink(10.0, 10.4, period), (true, Some(10.5)));
    assert_eq!(blink(10.0, 10.5, period), (false, Some(11.0)));
    assert_eq!(blink(10.0, 11.2, period), (true, Some(11.5)));
}

#[test]
fn a_caret_that_does_not_blink_asks_for_no_frame() {
    assert_eq!(blink(10.0, 99.0, None), (true, None));
    assert_eq!(blink(10.0, 99.0, Some(0.0)), (true, None));
    // A clock that stepped back counts as no time at all.
    assert_eq!(blink(10.0, 3.0, Some(0.5)), (true, Some(10.5)));
}

#[test]
fn a_field_has_one_line_or_several_as_its_editor_says() {
    let title = Editor::with_text(Mode::SingleLine, "notities");
    let note = Editor::new(Mode::MultiLine);
    let one = Field::new("Titel", &title);
    let several = Field::new("Notitie", &note).placeholder("Schrijf iets");
    assert!(!one.multiline());
    assert_eq!(one.fit(120.0), Fit::FREE);
    assert!(several.multiline());
    assert_eq!(several.fit(120.0), Fit::wrap(120.0));
    assert_eq!(several.placeholder, "Schrijf iets");
}

#[test]
fn a_point_is_turned_back_into_a_place_in_the_text() {
    let text = Typesetter::new().unwrap();
    let mut memory = Memory::new(0.0);
    memory.origin = Point::new(40.0, 10.0);
    let shown = "notities";
    let layout = text.layout(shown, BODY, Fit::FREE).unwrap();
    let third = layout.caret(3).unwrap().left();
    let near = Point::new(40.0 + third + 0.5, 20.0);
    assert_eq!(memory.index_at(&text, shown, near), Some(3));
    assert_eq!(
        memory.index_at(&text, shown, Point::new(0.0, 20.0)),
        Some(0)
    );
    assert_eq!(
        memory.index_at(&text, shown, Point::new(900.0, 20.0)),
        Some(8)
    );
}

#[test]
fn a_field_fades_only_where_text_is_hidden() {
    let fade = |shift: f32, text: Size| edges(Point::new(shift, 0.0), text, ROOM, false);
    let short = Size::new(60.0, 20.0);
    assert_eq!(fade(0.0, short), Fade::Horizontal(0.0, 0.0));
    assert_eq!(fade(0.0, LONG), Fade::Horizontal(0.0, FIELD_FADE));
    assert_eq!(fade(50.0, LONG), Fade::Horizontal(FIELD_FADE, FIELD_FADE));
    assert_eq!(fade(200.0, LONG), Fade::Horizontal(FIELD_FADE, 0.0));
    // A little hidden text gives a short fade, so the first letter that
    // is in view is not dimmed more than the hidden part is long.
    assert_eq!(
        fade(4.0, Size::new(104.0, 20.0)),
        Fade::Horizontal(4.0, 0.0)
    );
}

#[test]
fn a_field_of_several_lines_fades_above_and_below() {
    let tall = Size::new(100.0, 200.0);
    let room = Size::new(100.0, 60.0);
    let fade = |shift: f32| edges(Point::new(0.0, shift), tall, room, true);
    assert_eq!(fade(0.0), Fade::Vertical(0.0, FIELD_FADE));
    assert_eq!(fade(140.0), Fade::Vertical(FIELD_FADE, 0.0));
}
