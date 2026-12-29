use super::*;
use crate::fullscreen::snapshot::{Owner, Rect};

/// The monitor of the panel, and a second one to its right.
const MAIN: Rect = Rect::new(0, 0, 1920, 1080);
const SIDE: Rect = Rect::new(1920, 0, 3840, 1080);

/// A borderless window that takes all of a monitor.
fn full(id: isize, monitor: Rect) -> Window {
    Window {
        id: WindowId(id),
        root: WindowId(id),
        client: monitor,
        monitor,
        visible: true,
        minimized: false,
        maximized: false,
        framed: false,
        cloaked: false,
        owner: Owner::Other,
    }
}

/// An ordinary window somewhere on a monitor.
fn normal(id: isize, monitor: Rect) -> Window {
    Window {
        client: Rect::new(
            monitor.left + 100,
            monitor.top + 131,
            monitor.left + 900,
            monitor.top + 700,
        ),
        framed: true,
        ..full(id, monitor)
    }
}

/// A maximized window with a title bar, above a taskbar of 48 pixels.
fn maximized(id: isize, monitor: Rect) -> Window {
    Window {
        client: Rect::new(
            monitor.left,
            monitor.top + 31,
            monitor.right,
            monitor.bottom - 48,
        ),
        maximized: true,
        framed: true,
        ..full(id, monitor)
    }
}

fn snapshot(foreground: Option<Window>, held: Option<Window>) -> Snapshot {
    Snapshot {
        foreground,
        held,
        panel_monitor: MAIN,
        user: UserState::Ordinary,
    }
}

fn clear() -> Decision {
    Decision {
        verdict: Verdict::Clear,
        hold: None,
    }
}

fn full_screen(reason: Reason, hold: isize) -> Decision {
    Decision {
        verdict: Verdict::FullScreen(reason),
        hold: Some(WindowId(hold)),
    }
}

#[test]
fn nothing_in_front_is_clear() {
    assert_eq!(decide(&snapshot(None, None)), clear());
}

#[test]
fn an_ordinary_or_maximized_window_is_clear() {
    assert_eq!(decide(&snapshot(Some(normal(1, MAIN)), None)), clear());
    assert_eq!(decide(&snapshot(Some(maximized(1, MAIN)), None)), clear());
}

#[test]
fn a_window_that_takes_the_whole_monitor_is_full_screen() {
    assert_eq!(
        decide(&snapshot(Some(full(1, MAIN)), None)),
        full_screen(Reason::App, 1)
    );
}

#[test]
fn a_window_that_reaches_past_the_monitor_is_full_screen_too() {
    let wide = Window {
        client: Rect::new(-1920, 0, 3840, 1080),
        ..full(1, SIDE)
    };
    assert_eq!(
        decide(&snapshot(Some(wide), None)),
        full_screen(Reason::App, 1)
    );
}

#[test]
fn one_pixel_short_of_the_monitor_is_not_full_screen() {
    for client in [
        Rect::new(1, 0, 1920, 1080),
        Rect::new(0, 1, 1920, 1080),
        Rect::new(0, 0, 1919, 1080),
        Rect::new(0, 0, 1920, 1079),
    ] {
        let window = Window {
            client,
            ..full(1, MAIN)
        };
        assert_eq!(decide(&snapshot(Some(window), None)), clear(), "{client:?}");
    }
}

#[test]
fn a_maximized_window_over_a_hidden_taskbar_is_not_full_screen() {
    // With a taskbar that hides itself a maximized window reaches every
    // edge. A browser draws its own title bar, so even the part it draws
    // in does.
    let browser = Window {
        client: MAIN,
        maximized: true,
        framed: true,
        ..full(1, MAIN)
    };
    assert_eq!(decide(&snapshot(Some(browser), None)), clear());
}

#[test]
fn a_borderless_window_may_be_maximized_and_still_be_full_screen() {
    let game = Window {
        maximized: true,
        ..full(1, MAIN)
    };
    assert_eq!(
        decide(&snapshot(Some(game), None)),
        full_screen(Reason::App, 1)
    );
}

#[test]
fn a_full_screen_window_on_another_monitor_is_clear() {
    assert_eq!(decide(&snapshot(Some(full(1, SIDE)), None)), clear());
}

#[test]
fn windows_the_user_cannot_see_do_not_count() {
    let hidden = Window {
        visible: false,
        ..full(1, MAIN)
    };
    let minimized = Window {
        minimized: true,
        ..full(1, MAIN)
    };
    let cloaked = Window {
        cloaked: true,
        ..full(1, MAIN)
    };
    for window in [hidden, minimized, cloaked] {
        assert_eq!(decide(&snapshot(Some(window), None)), clear(), "{window:?}");
    }
}

#[test]
fn the_desktop_and_our_own_windows_are_never_full_screen() {
    for owner in [Owner::Shell, Owner::Notch] {
        let window = Window {
            owner,
            ..full(1, MAIN)
        };
        assert_eq!(decide(&snapshot(Some(window), None)), clear(), "{owner:?}");
    }
}

#[test]
fn a_video_stays_full_screen_while_the_user_works_on_another_monitor() {
    let video = full(1, MAIN);
    for elsewhere in [normal(2, SIDE), maximized(2, SIDE)] {
        assert_eq!(
            decide(&snapshot(Some(elsewhere), Some(video))),
            full_screen(Reason::App, 1),
            "{elsewhere:?}"
        );
    }
}

#[test]
fn a_full_screen_window_on_the_other_monitor_does_not_end_the_first() {
    assert_eq!(
        decide(&snapshot(Some(full(2, SIDE)), Some(full(1, MAIN)))),
        full_screen(Reason::App, 1)
    );
}

#[test]
fn the_desktop_or_the_taskbar_in_front_does_not_end_full_screen() {
    let desktop = Window {
        owner: Owner::Shell,
        client: Rect::new(0, 0, 3840, 1080),
        ..full(9, MAIN)
    };
    assert_eq!(
        decide(&snapshot(Some(desktop), Some(full(1, MAIN)))),
        full_screen(Reason::App, 1)
    );
    assert_eq!(
        decide(&snapshot(None, Some(full(1, MAIN)))),
        full_screen(Reason::App, 1)
    );
}

#[test]
fn another_window_in_front_on_the_same_monitor_ends_full_screen() {
    for over in [normal(2, MAIN), maximized(2, MAIN)] {
        assert_eq!(
            decide(&snapshot(Some(over), Some(full(1, MAIN)))),
            clear(),
            "{over:?}"
        );
    }
}

#[test]
fn a_dialog_of_the_full_screen_window_does_not_end_it() {
    let dialog = Window {
        root: WindowId(1),
        ..normal(2, MAIN)
    };
    assert_eq!(
        decide(&snapshot(Some(dialog), Some(full(1, MAIN)))),
        full_screen(Reason::App, 1)
    );
}

#[test]
fn a_full_screen_child_and_its_dialog_share_their_main_window() {
    // Some players show the picture in a window owned by their main one.
    let picture = Window {
        root: WindowId(7),
        ..full(1, MAIN)
    };
    let dialog = Window {
        root: WindowId(7),
        ..normal(2, MAIN)
    };
    assert_eq!(
        decide(&snapshot(Some(dialog), Some(picture))),
        full_screen(Reason::App, 1)
    );
}

#[test]
fn what_was_held_ends_when_it_no_longer_fills_the_monitor() {
    let left = normal(1, MAIN);
    let minimized = Window {
        minimized: true,
        ..full(1, MAIN)
    };
    let closed = Window {
        visible: false,
        ..full(1, MAIN)
    };
    for held in [left, minimized, closed] {
        assert_eq!(
            decide(&snapshot(Some(normal(2, SIDE)), Some(held))),
            clear(),
            "{held:?}"
        );
        assert_eq!(decide(&snapshot(None, Some(held))), clear(), "{held:?}");
    }
}

#[test]
fn a_new_full_screen_window_takes_over_from_the_held_one() {
    assert_eq!(
        decide(&snapshot(Some(full(2, MAIN)), Some(full(1, MAIN)))),
        full_screen(Reason::App, 2)
    );
}

#[test]
fn presenting_counts_whatever_is_in_front() {
    let presenting = |foreground, held| Snapshot {
        user: UserState::Presentation,
        ..snapshot(foreground, held)
    };
    assert_eq!(
        decide(&presenting(None, None)),
        Decision {
            verdict: Verdict::FullScreen(Reason::Presentation),
            hold: None
        }
    );
    assert_eq!(
        decide(&presenting(Some(normal(1, SIDE)), None)).verdict,
        Verdict::FullScreen(Reason::Presentation)
    );
    // The window that fills the monitor is still remembered, for when
    // the presentation settings go off before the slide show ends.
    assert_eq!(
        decide(&presenting(Some(full(1, MAIN)), None)),
        full_screen(Reason::Presentation, 1)
    );
}

#[test]
fn a_program_with_the_screen_to_itself_counts_on_its_own_monitor() {
    let exclusive = |foreground| Snapshot {
        user: UserState::Exclusive,
        ..snapshot(foreground, None)
    };
    // The size such a program reports need not match the monitor.
    let odd = Window {
        client: Rect::new(0, 0, 1280, 720),
        ..full(1, MAIN)
    };
    assert_eq!(
        decide(&exclusive(Some(odd))),
        full_screen(Reason::Exclusive, 1)
    );
    assert_eq!(
        decide(&exclusive(Some(full(1, MAIN)))),
        full_screen(Reason::Exclusive, 1)
    );
    assert_eq!(decide(&exclusive(Some(normal(1, SIDE)))), clear());
    assert_eq!(decide(&exclusive(None)), clear());
}

#[test]
fn an_unknown_monitor_is_never_full_screen() {
    let unknown = Snapshot {
        panel_monitor: Rect::default(),
        ..snapshot(Some(full(1, MAIN)), Some(full(1, MAIN)))
    };
    assert_eq!(decide(&unknown), clear());
}

#[test]
fn only_a_full_screen_verdict_is_full_screen() {
    assert!(!Verdict::Clear.is_full_screen());
    assert!(Verdict::FullScreen(Reason::App).is_full_screen());
}
