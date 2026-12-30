//! Coming out, opening, closing and going back.

use std::time::Duration;

use notch::platform::window;
use notch::reveal::{Mode, State};
use notch::theme::reveal::{CLOSE_MS, DWELL_MS, HIDE_MS, PUSH_SETTLE_MS, REST_MS};

use crate::support::{
    FAR_AWAY, ON_EDGE, ON_NOTCH, ON_PANEL, SETTLE_MS, on_a_hidden_desktop, rig, windows_finds_it_at,
};

#[test]
fn a_push_against_the_edge_reveals_and_a_touch_does_not() {
    on_a_hidden_desktop(|| {
        let rig = rig(Mode::AutoHide, "push");
        assert!(!window::is_visible(rig.panel.id()));
        rig.point_at(Some(ON_EDGE));
        // The mouse was still on its way up when the cursor got there.
        rig.push_up(900);
        rig.pass(u64::from(PUSH_SETTLE_MS) * 2);
        // A nudge is no push.
        rig.push_up(30);
        assert_eq!(rig.panel.state(), State::Hidden);
        assert!(!window::is_visible(rig.panel.id()));
        rig.push_up(60);
        rig.push_up(60);
        assert_eq!(rig.panel.state(), State::Small);
        assert!(window::is_visible(rig.panel.id()));
        assert!(rig.panel.is_animating());
    });
}

#[test]
fn resting_on_the_edge_reveals_after_the_dwell() {
    on_a_hidden_desktop(|| {
        let rig = rig(Mode::AutoHide, "dwell");
        rig.point_at(Some(ON_EDGE));
        rig.pass(u64::from(DWELL_MS) - 100);
        assert_eq!(rig.panel.state(), State::Hidden);
        rig.pass(200);
        assert_eq!(rig.panel.state(), State::Small);
        assert!(window::is_visible(rig.panel.id()));
    });
}

#[test]
fn it_opens_under_the_pointer_and_closes_and_hides_after_it_left() {
    on_a_hidden_desktop(|| {
        let rig = rig(Mode::AutoHide, "cycle");
        let window = rig.panel.id();
        rig.panel.toggle();
        rig.pass(SETTLE_MS);
        rig.point_at(Some(ON_NOTCH));
        rig.pass(u64::from(REST_MS) + 50);
        assert_eq!(rig.panel.state(), State::Open);
        rig.pass(SETTLE_MS);
        assert!(!rig.panel.is_animating());
        assert!(windows_finds_it_at(window, ON_PANEL));

        rig.point_at(Some(FAR_AWAY));
        rig.pass(u64::from(CLOSE_MS) - 100);
        assert_eq!(rig.panel.state(), State::Open);
        rig.pass(200);
        assert_eq!(rig.panel.state(), State::Small);
        rig.pass(u64::from(HIDE_MS) + 100);
        assert_eq!(rig.panel.state(), State::Hidden);
        rig.pass(SETTLE_MS);
        assert!(!window::is_visible(window));
        assert!(!rig.panel.is_animating());
    });
}

#[test]
fn nothing_is_drawn_once_it_is_hidden_or_at_rest() {
    on_a_hidden_desktop(|| {
        let rig = rig(Mode::AutoHide, "idle");
        rig.panel.toggle();
        rig.pass(SETTLE_MS);
        let at_rest = rig.panel.frame_stats().frames;
        assert!(at_rest > 5);
        // The real timers of the window get their chance too.
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(window::pump(), None);
        rig.pass(500);
        assert_eq!(rig.panel.frame_stats().frames, at_rest);

        rig.panel.toggle();
        rig.pass(SETTLE_MS);
        assert!(!window::is_visible(rig.panel.id()));
        let hidden = rig.panel.frame_stats().frames;
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(window::pump(), None);
        rig.pass(5000);
        assert_eq!(rig.panel.frame_stats().frames, hidden);
    });
}
