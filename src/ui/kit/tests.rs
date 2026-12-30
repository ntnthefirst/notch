//! Whole frames, drawn into an image in memory: what a frame records and
//! what it still asks for afterwards.

use super::*;
use crate::dev::offscreen::Offscreen;
use crate::edit::Mode;
use crate::geometry::Size;
use crate::motion::Pace;
use crate::render::Fade;
use crate::ui::{Button, Field, Key, Phase, Role, Row, Status};

const SIZE: Size = Size::new(200.0, 80.0);
const BUTTON: Id = Id::new("button");
const FIELD: Id = Id::new("field");
const ON_BUTTON: Point = Point::new(40.0, 20.0);

const FIELD_RECT: Rect = Rect::new(8.0, 44.0, 160.0, 28.0);

fn page(ui: &mut Ui<'_>, title: &Editor) -> Result<()> {
    let button = Rect::new(8.0, 8.0, 80.0, 28.0);
    ui.button(BUTTON, button, Button::new("Klaar"))?;
    ui.text_field(FIELD, FIELD_RECT, &Field::new("Titel", title))
}

/// Draws one frame of the page around `title` and says what it still
/// asks for.
fn frame_with(offscreen: &Offscreen, kit: &mut Kit, env: &Env<'_>, title: &Editor) -> Needs {
    let target = offscreen.target(SIZE, env.scale).unwrap();
    let (_, needs) = target
        .draw(|canvas| kit.paint(canvas, env, |ui| page(ui, title)))
        .unwrap();
    needs
}

fn frame(offscreen: &Offscreen, kit: &mut Kit, env: &Env<'_>) -> Needs {
    let title = Editor::with_text(Mode::SingleLine, "Melk");
    frame_with(offscreen, kit, env, &title)
}

fn stage() -> (Offscreen, Kit) {
    (Offscreen::new().unwrap(), Kit::new().unwrap())
}

#[test]
fn a_frame_records_what_it_drew() {
    let (offscreen, mut kit) = stage();
    frame(&offscreen, &mut kit, &Env::dark(1.0, 0.0));
    let recorded = kit.frame();
    let button = recorded.get(BUTTON).unwrap();
    assert_eq!(button.role, Role::Button);
    assert_eq!(recorded.name(button), "Klaar");
    let field = recorded.get(FIELD).unwrap();
    assert_eq!(field.role, Role::TextField);
    assert_eq!(recorded.name(field), "Titel");
    assert_eq!(recorded.hit(ON_BUTTON).map(|hit| hit.id), Some(BUTTON));
}

#[test]
fn what_a_row_or_a_state_shows_besides_its_name_is_recorded_too() {
    let (offscreen, mut kit) = stage();
    let target = offscreen.target(SIZE, 1.0).unwrap();
    let (first, second) = (Id::new("first"), Id::new("second"));
    let area = Rect::new(0.0, 0.0, SIZE.width, SIZE.height);
    target
        .draw(|canvas| {
            kit.paint(canvas, &Env::dark(1.0, 0.0), |ui| {
                let row = Row::new("Tandarts").subtitle("Controle").value("14:15");
                ui.row(first, area, row.position(2, 6))?;
                ui.status(second, area, Status::empty("Leeg", "Zet hier iets neer."))
            })
        })
        .unwrap();
    let recorded = kit.frame();
    let row = recorded.get(first).unwrap();
    assert_eq!(recorded.also(row), "Controle, 14:15");
    assert_eq!(row.position, Some((2, 6)));
    let state = recorded.get(second).unwrap();
    assert_eq!(recorded.also(state), "Zet hier iets neer.");
}

#[test]
fn a_frame_at_rest_asks_for_nothing() {
    let (offscreen, mut kit) = stage();
    for scale in [1.0, 1.5, 2.0] {
        assert!(frame(&offscreen, &mut kit, &Env::dark(scale, 0.0)).is_idle());
    }
}

#[test]
fn the_pointer_sets_a_button_moving_until_it_has_arrived() {
    let (offscreen, mut kit) = stage();
    frame(&offscreen, &mut kit, &Env::dark(1.0, 0.0));
    assert_eq!(kit.handle(Event::Move(ON_BUTTON), 1.0), Action::None);
    assert!(frame(&offscreen, &mut kit, &Env::dark(1.0, 1.0)).animating);
    assert!(frame(&offscreen, &mut kit, &Env::dark(1.0, 9.0)).is_idle());
}

#[test]
fn with_animations_off_nothing_moves() {
    let (offscreen, mut kit) = stage();
    let still = |now| Env {
        pace: Pace::Reduced,
        ..Env::dark(1.0, now)
    };
    frame(&offscreen, &mut kit, &still(0.0));
    kit.handle(Event::Move(ON_BUTTON), 1.0);
    assert!(frame(&offscreen, &mut kit, &still(1.0)).is_idle());
}

#[test]
fn a_click_is_resolved_against_the_frame_that_was_drawn() {
    let (offscreen, mut kit) = stage();
    assert_eq!(kit.handle(Event::Down(ON_BUTTON), 0.0), Action::Unused);
    frame(&offscreen, &mut kit, &Env::dark(1.0, 0.0));
    kit.handle(Event::Down(ON_BUTTON), 1.0);
    assert_eq!(
        kit.handle(Event::Up(ON_BUTTON), 1.1),
        Action::Activate(BUTTON)
    );
}

#[test]
fn a_field_with_the_keyboard_only_wakes_for_its_caret() {
    let (offscreen, mut kit) = stage();
    kit.interaction_mut().set_focus(Some(FIELD), true);
    frame(&offscreen, &mut kit, &Env::dark(1.0, 0.0));
    let needs = frame(&offscreen, &mut kit, &Env::dark(1.0, 9.0));
    assert!(!needs.animating);
    assert!(needs.wake_at.is_some_and(|time| time > 9.0));
    // A caret that does not blink leaves nothing to wake for.
    let steady = Env {
        caret_blink: None,
        ..Env::dark(1.0, 9.0)
    };
    assert!(frame(&offscreen, &mut kit, &steady).is_idle());
}

#[test]
fn releasing_lets_go_of_text_frame_and_pointer() {
    let (offscreen, mut kit) = stage();
    frame(&offscreen, &mut kit, &Env::dark(1.0, 0.0));
    kit.handle(Event::Move(ON_BUTTON), 1.0);
    assert!(kit.typesetter().cached() > 0);
    kit.release();
    assert_eq!(kit.typesetter().cached(), 0);
    assert!(kit.frame().elements().is_empty());
    assert_eq!(kit.interaction().hovered(), None);
}

#[test]
fn the_pointer_and_the_keys_reach_the_editor_of_a_field() {
    let (offscreen, mut kit) = stage();
    let mut title = Editor::with_text(Mode::SingleLine, "Melk en brood");
    let env = Env::dark(1.0, 0.0);
    frame_with(&offscreen, &mut kit, &env, &title);
    // A press at the far left of the field puts the caret before the text.
    let start = Point::new(FIELD_RECT.left() + 2.0, FIELD_RECT.center().y);
    let Action::Point { id, pointed } = kit.handle(Event::Down(start), 1.0) else {
        panic!("the press is on the field");
    };
    assert_eq!((id, pointed.phase, pointed.clicks), (FIELD, Phase::Down, 1));
    kit.point_text(id, &mut title, pointed, false);
    assert_eq!(title.selection(), 0..0);
    assert_eq!(kit.interaction().focused(), Some(FIELD));
    // Dragging to the far right selects everything.
    let end = Point::new(FIELD_RECT.right() - 2.0, start.y);
    let Action::Point { pointed, .. } = kit.handle(Event::Move(end), 1.1) else {
        panic!("the field follows the pointer");
    };
    kit.point_text(FIELD, &mut title, pointed, false);
    assert_eq!(title.selection(), 0..title.len());
    kit.handle(Event::Up(end), 1.2);
    // A second press on the same spot takes the word there.
    kit.handle(Event::Down(start), 2.0);
    kit.handle(Event::Up(start), 2.05);
    let Action::Point { pointed, .. } = kit.handle(Event::Down(start), 2.1) else {
        panic!("the press is on the field");
    };
    kit.point_text(FIELD, &mut title, pointed, false);
    assert_eq!(title.selection(), 0..4);
    let end_key = Stroke::new(Key::End);
    assert_eq!(kit.type_key(FIELD, &mut title, end_key), Typed::Used);
    assert_eq!(title.caret(), title.len());
    // What a field of one line has no use for goes back to the page.
    let up = Stroke::new(Key::Up);
    assert_eq!(kit.type_key(FIELD, &mut title, up), Typed::Unused);
}

#[test]
fn the_caret_of_a_field_is_known_after_it_was_drawn() {
    let (offscreen, mut kit) = stage();
    assert_eq!(kit.caret_rect(FIELD), None);
    let mut title = Editor::with_text(Mode::SingleLine, "Melk");
    frame_with(&offscreen, &mut kit, &Env::dark(1.0, 0.0), &title);
    let at_end = kit.caret_rect(FIELD).unwrap();
    assert!(FIELD_RECT.contains(Point::new(at_end.left(), at_end.center().y)));
    title.set_caret(0, false);
    frame_with(&offscreen, &mut kit, &Env::dark(1.0, 0.1), &title);
    let at_start = kit.caret_rect(FIELD).unwrap();
    assert!(at_start.left() < at_end.left());
    assert_eq!(at_start.height(), at_end.height());
}

#[test]
fn what_is_cut_off_is_recorded_as_hidden_and_takes_no_pointer() {
    let (offscreen, mut kit) = stage();
    let target = offscreen.target(SIZE, 1.0).unwrap();
    let env = Env::dark(1.0, 0.0);
    let view = Rect::new(0.0, 0.0, 48.0, 80.0);
    let button = Rect::new(8.0, 8.0, 80.0, 28.0);
    target
        .draw(|canvas| {
            kit.paint(canvas, &env, |ui| {
                ui.clipped(view, Fade::Horizontal(0.0, 0.0), |ui| {
                    ui.button(BUTTON, button, Button::new("Klaar"))
                })
            })
        })
        .unwrap();
    let recorded = kit.frame().get(BUTTON).unwrap();
    assert_eq!(recorded.rect, button);
    assert_eq!(recorded.visible.right(), view.right());
    let hit = |x: f32| kit.frame().hit(Point::new(x, 20.0)).map(|hit| hit.id);
    assert_eq!(hit(40.0), Some(BUTTON));
    assert_eq!(hit(60.0), None);
    // The cut ends with what was drawn in it.
    let pixels = target.pixels().unwrap();
    assert_eq!(pixels.get(60, 20).map(|pixel| pixel.a), Some(0));
}

/// Draws `page` at a text size of `text` and hands over the kit.
fn enlarged(text: f32, page: impl Fn(&mut Ui<'_>) -> Result<()>) -> Kit {
    let (offscreen, mut kit) = stage();
    kit.typesetter().set_text_scale(text);
    let target = offscreen.target(SIZE, 1.0).unwrap();
    let env = Env::dark(1.0, 0.0);
    target
        .draw(|canvas| kit.paint(canvas, &env, &page))
        .unwrap();
    kit
}

#[test]
fn a_button_never_asks_for_more_room_than_its_label_can_fill() {
    // At the largest text size the label of a button of the usual height
    // is as large as that height allows, and no larger.
    let width = std::cell::Cell::new((0.0, 0.0));
    enlarged(1.4, |ui| {
        width.set((ui.button_width("Deelnemen")?, 0.0));
        Ok(())
    });
    enlarged(2.25, |ui| {
        width.set((width.get().0, ui.button_width("Deelnemen")?));
        Ok(())
    });
    let (at_full_height, at_most) = width.get();
    assert!((at_full_height - at_most).abs() <= 1.0, "{width:?}");
}

#[test]
fn large_text_on_a_button_gives_way_before_it_is_cut_off() {
    enlarged(2.25, |ui| {
        let label = "Naar gesprek";
        let room = Size::new(92.0, 28.0);
        let style = ui.label_style(label, crate::theme::typography::BODY, room)?;
        assert!(ui.width_of(label, style)? <= room.width);
        assert!(ui.typesetter().scaled(style).size >= 14.0 - 0.01);
        // What does not fit at 100% either is cut off, not made smaller.
        let style = ui.label_style(label, crate::theme::typography::BODY, Size::new(20.0, 28.0))?;
        assert!((ui.typesetter().scaled(style).size - 14.0).abs() < 0.01);
        Ok(())
    });
}

#[test]
fn a_state_gives_up_its_mark_and_its_small_print_when_text_is_large() {
    use crate::icons::Icon;
    use crate::ui::{Status, Tone};
    const STATE: Id = Id::new("state");
    let rect = Rect::new(0.0, 0.0, 200.0, 80.0);
    let page = |ui: &mut Ui<'_>| {
        let status = Status::empty("Leeg", "Hier komt straks iets te staan, zodra het er is.")
            .icon(Icon::Note, Tone::Tertiary);
        ui.status(STATE, rect, status)
    };
    let height = |text: f32| {
        let kit = enlarged(text, page);
        kit.frame().get(STATE).unwrap().rect.height()
    };
    // 24 for the mark, 8, a line of 20, 4 and two lines of 16 do not fit.
    assert_eq!(height(1.0), 20.0 + 4.0 + 2.0 * 16.0);
    for text in [1.5, 2.25] {
        assert!(height(text) <= rect.height(), "{text}");
    }
}
