//! What stands on the panel: when it is drawn, what it hears, and that a
//! window without anything to do has no timer.

use std::rc::Rc;

use notch::geometry::Point;
use notch::pages::{Input, Typing, Wheel};
use notch::panel::View;
use notch::panel::rig::{Recorder, Rig};
use notch::platform::keys::Held;
use notch::platform::message::{Axis, Button, Message, PointerEvent, Touch};
use notch::platform::px::PxPoint;
use notch::reveal::{Mode, State};
use notch::ui::{Key, Needs, Stroke};

use crate::support::{
    NOTCH_IN_WINDOW, ON_NOTCH, SETTLE_MS, monitor, on_a_hidden_desktop, rig, small,
};

fn with_content(rig: &Rig) -> Rc<Recorder> {
    let content = Rc::new(Recorder::default());
    rig.panel.connect(content.clone());
    content
}

fn press(rig: &Rig, button: Button, at: PxPoint) {
    rig.send(Message::Pointer(PointerEvent::Pressed(button), at));
    rig.send(Message::Pointer(PointerEvent::Released(button), at));
}

#[test]
fn it_is_drawn_on_every_view_and_told_when_it_is_gone() {
    on_a_hidden_desktop(|| {
        let rig = rig(Mode::AutoHide, "views");
        let content = with_content(&rig);
        assert_eq!(content.scenes.borrow().len(), 0);
        rig.panel.toggle();
        rig.pass(SETTLE_MS);
        let last = content.scenes.borrow().last().copied().unwrap();
        assert!(matches!(last.view, View::Small(body) if body.top() == 0.0));

        rig.panel.remote().open();
        rig.pass(300);
        rig.pass(SETTLE_MS);
        let between = |scene: &notch::panel::Scene| matches!(scene.view, View::Between(_));
        assert!(content.scenes.borrow().iter().any(between));
        let last = content.scenes.borrow().last().copied().unwrap();
        assert!(matches!(last.view, View::Open(_)));
        assert_eq!(content.fresh.get(), 1);
        assert_eq!(content.hidden.get(), 0);

        rig.panel.toggle();
        rig.pass(SETTLE_MS);
        assert_eq!(content.hidden.get(), 1);
        // Gone: time passes and nothing is drawn.
        let frames = content.scenes.borrow().len();
        rig.pass(5_000);
        rig.panel.remote().redraw();
        assert_eq!(content.scenes.borrow().len(), frames);
    });
}

#[test]
fn it_is_drawn_when_it_asks_and_not_more_often() {
    on_a_hidden_desktop(|| {
        let rig = small("asks");
        let content = with_content(&rig);
        rig.pass(100);
        let frames = || content.scenes.borrow().len();
        let before = frames();
        rig.pass(1_000);
        assert_eq!(frames(), before);
        content.needs.set(Needs {
            animating: true,
            wake_at: None,
        });
        rig.panel.remote().redraw();
        rig.pass(160);
        assert_eq!(frames(), before + 11);
        assert!(rig.panel.is_animating());
        content.needs.set(Needs::default());
        rig.pass(160);
        assert_eq!(frames(), before + 12);
        assert!(!rig.panel.is_animating());
    });
}

#[test]
fn a_lost_display_is_drawn_again_from_nothing() {
    on_a_hidden_desktop(|| {
        let rig = small("lost");
        let content = with_content(&rig);
        rig.pass(100);
        content.fails.set(true);
        rig.panel.remote().redraw();
        content.fails.set(false);
        let (frames, fresh) = (content.scenes.borrow().len(), content.fresh.get());
        rig.pass(1_000);
        assert_eq!(content.scenes.borrow().len(), frames + 1);
        assert_eq!(content.fresh.get(), fresh + 1);
    });
}

#[test]
fn another_scaling_gives_it_a_new_canvas() {
    on_a_hidden_desktop(|| {
        let rig = small("scaling");
        let content = with_content(&rig);
        let fresh = content.fresh.get();
        let bounds = rig.desk.monitor.get().unwrap().bounds;
        rig.desk.monitor.set(Some(monitor(bounds, 144)));
        rig.send(Message::SurroundingsChanged);
        assert_eq!(content.fresh.get(), fresh + 1);
        assert_eq!(content.scenes.borrow().last().unwrap().scale, 1.5);
    });
}

#[test]
fn pointer_wheel_and_middle_button_reach_it() {
    on_a_hidden_desktop(|| {
        let rig = small("pointer-input");
        let content = with_content(&rig);
        rig.desk.held.set(Held {
            shift: true,
            ctrl: false,
        });
        press(&rig, Button::Middle, NOTCH_IN_WINDOW);
        rig.send(Message::Wheel(Axis::Vertical, -120, ON_NOTCH));
        let spot = Point::new(400.5, 16.5);
        content.holds.set(true);
        press(&rig, Button::Primary, NOTCH_IN_WINDOW);
        assert_eq!(
            *content.inputs.borrow(),
            [
                Input::MiddleClick(spot),
                Input::Wheel(Wheel {
                    at: spot,
                    dx: 0,
                    dy: -120
                }),
                Input::Down {
                    at: spot,
                    shift: true,
                    ctrl: false
                },
                Input::Up(spot),
            ]
        );
        // The press was its own, so the notch stayed as it was.
        assert_eq!(rig.panel.state(), State::Small);
        content.holds.set(false);
        press(&rig, Button::Primary, NOTCH_IN_WINDOW);
        assert_eq!(rig.panel.state(), State::Open);
    });
}

#[test]
fn keys_and_characters_reach_it() {
    on_a_hidden_desktop(|| {
        let rig = small("keys");
        let content = with_content(&rig);
        rig.send(Message::KeyDown(0x27));
        rig.send(Message::KeyUp(0x27));
        for unit in "\r€".encode_utf16().chain("\u{1F600}".encode_utf16()) {
            rig.send(Message::Char(unit));
        }
        assert_eq!(
            *content.inputs.borrow(),
            [
                Input::Key(Stroke::new(Key::Right)),
                Input::KeyUp(Key::Right),
                Input::Text(Typing::Char('€')),
                Input::Text(Typing::Char('\u{1F600}')),
            ]
        );
    });
}

#[test]
fn a_finger_does_what_the_main_button_does() {
    on_a_hidden_desktop(|| {
        let rig = small("touch");
        let content = with_content(&rig);
        rig.send(Message::Touch(Touch::Down, ON_NOTCH));
        assert_eq!(rig.send(Message::OtherTouch), Some(0));
        rig.send(Message::Touch(Touch::Up, ON_NOTCH));
        rig.send(Message::TouchLeft);
        let spot = Point::new(400.5, 16.5);
        assert_eq!(
            content.inputs.borrow()[..3],
            [
                Input::Down {
                    at: spot,
                    shift: false,
                    ctrl: false
                },
                Input::Up(spot),
                Input::Leave,
            ]
        );
        assert_eq!(rig.panel.state(), State::Open);
        // The mouse lies elsewhere and does not count as leaving.
        rig.pass(3 * SETTLE_MS);
        assert_eq!(rig.panel.state(), State::Open);
    });
}

#[test]
fn escape_from_the_keyboard_of_windows_closes_the_panel_only() {
    on_a_hidden_desktop(|| {
        let rig = small("dismissed");
        rig.panel.remote().open();
        rig.pass(SETTLE_MS);
        rig.send(Message::Dismissed);
        assert_eq!(rig.panel.state(), State::Small);
    });
}

#[test]
fn a_notice_brings_the_notch_out_for_as_long_as_it_lasts() {
    on_a_hidden_desktop(|| {
        let rig = rig(Mode::AutoHide, "notice");
        rig.panel.remote().notice(true);
        rig.pass(10_000);
        assert_eq!(rig.panel.state(), State::Small);
        rig.panel.remote().notice(false);
        rig.pass(10_000);
        assert_eq!(rig.panel.state(), State::Hidden);
    });
}
