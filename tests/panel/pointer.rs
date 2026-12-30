//! Clicks, drags, the wheel and what passes through.

use std::cell::RefCell;
use std::rc::Rc;

use notch::panel::{Intents, MediaIntent, PageIntent};
use notch::platform::message::{Axis, Button, Message, PointerEvent};
use notch::platform::px::PxPoint;
use notch::platform::window::{self, reply};
use notch::reveal::{Mode, State};
use notch::theme::reveal::{DWELL_MS, REST_MS};

use crate::support::{
    NOTCH_IN_WINDOW, ON_EDGE, ON_NOTCH, ON_PANEL, SETTLE_MS, on_a_hidden_desktop, rig, small,
    windows_finds_it_at,
};

#[derive(Default)]
struct Heard {
    pages: RefCell<Vec<PageIntent>>,
    media: RefCell<Vec<MediaIntent>>,
}

impl Intents for Heard {
    fn page(&self, intent: PageIntent) {
        self.pages.borrow_mut().push(intent);
    }

    fn media(&self, intent: MediaIntent) {
        self.media.borrow_mut().push(intent);
    }
}

#[test]
fn clicks_pass_through_everywhere_but_on_the_shell() {
    on_a_hidden_desktop(|| {
        let rig = small("passthrough");
        let window = rig.panel.id();
        assert!(windows_finds_it_at(window, ON_NOTCH));
        // Inside the window, beside and below the notch.
        for beside in [ON_PANEL, PxPoint::new(960, 40), PxPoint::new(600, 5)] {
            assert!(!windows_finds_it_at(window, beside), "{beside:?}");
            assert_eq!(
                rig.send(Message::HitTest(beside)),
                Some(reply::NOTHING_HERE)
            );
        }
        assert_eq!(
            rig.send(Message::HitTest(ON_NOTCH)),
            Some(reply::ON_THE_WINDOW)
        );

        rig.point_at(Some(ON_NOTCH));
        rig.pass(u64::from(REST_MS) + SETTLE_MS);
        assert_eq!(rig.panel.state(), State::Open);
        assert!(windows_finds_it_at(window, ON_PANEL));
        assert!(!windows_finds_it_at(window, PxPoint::new(565, 100)));
        assert!(!windows_finds_it_at(window, PxPoint::new(960, 215)));
    });
}

#[test]
fn dragging_the_notch_up_tucks_it_away_until_it_is_toggled_back() {
    on_a_hidden_desktop(|| {
        let rig = rig(Mode::AutoHide, "tuck");
        rig.panel.toggle();
        rig.pass(SETTLE_MS);
        let press = PointerEvent::Pressed(Button::Primary);
        rig.send(Message::Pointer(press, NOTCH_IN_WINDOW));
        rig.send(Message::Pointer(PointerEvent::Moved, PxPoint::new(400, 2)));
        assert_eq!(rig.panel.state(), State::Small);
        rig.send(Message::Pointer(
            PointerEvent::Moved,
            PxPoint::new(400, -20),
        ));
        assert_eq!(rig.panel.state(), State::Tucked);
        let release = PointerEvent::Released(Button::Primary);
        rig.send(Message::Pointer(release, PxPoint::new(400, -20)));
        rig.pass(SETTLE_MS);
        assert!(!window::is_visible(rig.panel.id()));

        rig.point_at(Some(ON_EDGE));
        rig.pass(u64::from(DWELL_MS) + 200);
        assert_eq!(rig.panel.state(), State::Tucked);
        rig.panel.toggle();
        assert_eq!(rig.panel.state(), State::Small);
    });
}

#[test]
fn a_click_on_the_notch_opens_it() {
    on_a_hidden_desktop(|| {
        let rig = small("click");
        let press = PointerEvent::Pressed(Button::Primary);
        let release = PointerEvent::Released(Button::Primary);
        rig.send(Message::Pointer(press, NOTCH_IN_WINDOW));
        rig.send(Message::Pointer(release, NOTCH_IN_WINDOW));
        assert_eq!(rig.panel.state(), State::Open);
    });
}

#[test]
fn the_wheel_and_the_middle_button_reach_the_music_and_the_pages() {
    on_a_hidden_desktop(|| {
        let rig = small("intents");
        let heard = Rc::new(Heard::default());
        rig.panel.connect(heard.clone());
        rig.send(Message::Wheel(Axis::Horizontal, 120, PxPoint::default()));
        rig.send(Message::Wheel(Axis::Vertical, 120, PxPoint::default()));
        rig.send(Message::Wheel(Axis::Vertical, -360, PxPoint::default()));
        let press = PointerEvent::Pressed(Button::Middle);
        let release = PointerEvent::Released(Button::Middle);
        rig.send(Message::Pointer(press, NOTCH_IN_WINDOW));
        rig.send(Message::Pointer(release, NOTCH_IN_WINDOW));
        assert_eq!(
            *heard.media.borrow(),
            [
                MediaIntent::NextTrack,
                MediaIntent::VolumeStep(1),
                MediaIntent::VolumeStep(-3),
                MediaIntent::ToggleMute,
            ]
        );
        assert_eq!(rig.panel.state(), State::Small);

        rig.point_at(Some(ON_NOTCH));
        rig.pass(u64::from(REST_MS) + SETTLE_MS);
        assert_eq!(rig.panel.state(), State::Open);
        rig.send(Message::Wheel(Axis::Horizontal, -120, PxPoint::default()));
        assert_eq!(*heard.pages.borrow(), [PageIntent::Previous]);
    });
}
