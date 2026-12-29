//! What is known about the screen at one moment, as plain values. Pure: a
//! test writes a snapshot down, the platform part fills one in.

/// A rectangle on screen, in pixels. The right and bottom edges are the
/// first column and row outside it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub const fn is_empty(&self) -> bool {
        self.right <= self.left || self.bottom <= self.top
    }

    /// Whether every pixel of `other` lies inside this rectangle. Nothing
    /// covers an empty rectangle: that is a monitor that is not known.
    pub const fn covers(&self, other: &Self) -> bool {
        !other.is_empty()
            && self.left <= other.left
            && self.top <= other.top
            && self.right >= other.right
            && self.bottom >= other.bottom
    }
}

/// Names a window for as long as it exists.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WindowId(pub isize);

/// Whose window it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    /// The program that shows the desktop and the taskbar. Its windows,
    /// such as the desktop itself and the list of open windows, span a
    /// whole monitor without being an app the user works in.
    Shell,
    /// This app.
    Notch,
    Other,
}

impl Owner {
    /// The owner of a window of the process `process`, given the process
    /// of the shell, if there is a shell, and that of this app.
    pub fn of(process: u32, shell: Option<u32>, notch: u32) -> Self {
        if process == notch {
            Self::Notch
        } else if shell == Some(process) {
            Self::Shell
        } else {
            Self::Other
        }
    }
}

/// One top-level window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    pub id: WindowId,
    /// The window at the root of the chain of owners: the main window a
    /// dialog belongs to, or the window itself when nothing owns it.
    pub root: WindowId,
    /// The part of the window its program draws in, without title bar and
    /// borders.
    pub client: Rect,
    /// The whole monitor the window is on, or mostly on.
    pub monitor: Rect,
    pub visible: bool,
    pub minimized: bool,
    pub maximized: bool,
    /// Has a title bar, or a border to resize it by.
    pub framed: bool,
    /// Kept off screen by Windows while it still counts as visible, like
    /// a window on another virtual desktop.
    pub cloaked: bool,
    pub owner: Owner,
}

impl Window {
    /// Whether this is a window of another app that the user can see.
    pub fn counts(&self) -> bool {
        self.visible && !self.minimized && !self.cloaked && self.owner == Owner::Other
    }

    /// Whether the window takes the whole monitor for itself. A window
    /// that is merely maximized does not, even where it reaches every
    /// edge because the taskbar hides itself.
    pub fn fills(&self, monitor: &Rect) -> bool {
        self.client.covers(monitor) && !(self.maximized && self.framed)
    }
}

/// What Windows says the user is doing, as far as it matters here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UserState {
    #[default]
    Ordinary,
    /// A program has a screen to itself, the way older games take it.
    Exclusive,
    /// The user turned on the presentation settings of Windows.
    Presentation,
}

impl UserState {
    /// Reads the answer of `SHQueryUserNotificationState`.
    pub const fn from_code(code: i32) -> Self {
        match code {
            3 => Self::Exclusive,
            4 => Self::Presentation,
            _ => Self::Ordinary,
        }
    }
}

/// Everything a decision is based on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Snapshot {
    /// The window in front, if there is one.
    pub foreground: Option<Window>,
    /// The window that was found to fill the monitor of the panel
    /// earlier, as it is now, if it still exists.
    pub held: Option<Window>,
    /// The whole monitor the panel is on.
    pub panel_monitor: Rect,
    pub user: UserState,
}

#[cfg(test)]
mod tests {
    use windows::Win32::UI::Shell::{
        QUNS_ACCEPTS_NOTIFICATIONS, QUNS_APP, QUNS_BUSY, QUNS_NOT_PRESENT, QUNS_PRESENTATION_MODE,
        QUNS_QUIET_TIME, QUNS_RUNNING_D3D_FULL_SCREEN,
    };

    use super::*;

    const MONITOR: Rect = Rect::new(0, 0, 1920, 1080);

    fn window(client: Rect) -> Window {
        Window {
            id: WindowId(1),
            root: WindowId(1),
            client,
            monitor: MONITOR,
            visible: true,
            minimized: false,
            maximized: false,
            framed: false,
            cloaked: false,
            owner: Owner::Other,
        }
    }

    #[test]
    fn a_rectangle_covers_itself_and_what_lies_inside_it() {
        assert!(MONITOR.covers(&MONITOR));
        assert!(MONITOR.covers(&Rect::new(10, 10, 20, 20)));
        assert!(Rect::new(-8, -8, 1928, 1088).covers(&MONITOR));
        assert!(!Rect::new(10, 10, 20, 20).covers(&MONITOR));
        assert!(!MONITOR.covers(&Rect::new(1900, 0, 1921, 10)));
    }

    #[test]
    fn nothing_covers_an_empty_rectangle() {
        for empty in [
            Rect::default(),
            Rect::new(5, 5, 5, 9),
            Rect::new(5, 5, 9, 5),
            Rect::new(9, 9, 5, 5),
        ] {
            assert!(empty.is_empty(), "{empty:?}");
            assert!(!MONITOR.covers(&empty), "{empty:?}");
        }
        assert!(!MONITOR.is_empty());
    }

    #[test]
    fn monitors_left_of_and_above_the_main_one_work_the_same() {
        let left = Rect::new(-2560, -200, 0, 1240);
        assert!(left.covers(&left));
        assert!(!left.covers(&MONITOR));
        assert!(window(left).fills(&left));
        assert!(!window(left).fills(&MONITOR));
    }

    #[test]
    fn the_owner_follows_from_the_process() {
        assert_eq!(Owner::of(10, Some(20), 30), Owner::Other);
        assert_eq!(Owner::of(20, Some(20), 30), Owner::Shell);
        assert_eq!(Owner::of(30, Some(20), 30), Owner::Notch);
        // Without a shell, as while Explorer restarts, nothing is its.
        assert_eq!(Owner::of(20, None, 30), Owner::Other);
    }

    #[test]
    fn a_window_counts_when_it_is_seen_and_of_another_app() {
        assert!(window(MONITOR).counts());
        let unseen = [
            Window {
                visible: false,
                ..window(MONITOR)
            },
            Window {
                minimized: true,
                ..window(MONITOR)
            },
            Window {
                cloaked: true,
                ..window(MONITOR)
            },
            Window {
                owner: Owner::Shell,
                ..window(MONITOR)
            },
            Window {
                owner: Owner::Notch,
                ..window(MONITOR)
            },
        ];
        for window in unseen {
            assert!(!window.counts(), "{window:?}");
        }
    }

    #[test]
    fn maximized_with_a_frame_never_fills_a_monitor() {
        let maximized = Window {
            maximized: true,
            framed: true,
            ..window(MONITOR)
        };
        assert!(!maximized.fills(&MONITOR));
        let framed = Window {
            framed: true,
            ..window(MONITOR)
        };
        assert!(framed.fills(&MONITOR));
    }

    #[test]
    fn the_answer_of_windows_is_read_by_its_own_numbers() {
        assert_eq!(
            UserState::from_code(QUNS_RUNNING_D3D_FULL_SCREEN.0),
            UserState::Exclusive
        );
        assert_eq!(
            UserState::from_code(QUNS_PRESENTATION_MODE.0),
            UserState::Presentation
        );
        for ordinary in [
            QUNS_NOT_PRESENT,
            QUNS_BUSY,
            QUNS_ACCEPTS_NOTIFICATIONS,
            QUNS_QUIET_TIME,
            QUNS_APP,
        ] {
            assert_eq!(UserState::from_code(ordinary.0), UserState::Ordinary);
        }
        assert_eq!(UserState::from_code(0), UserState::Ordinary);
        assert_eq!(UserState::from_code(99), UserState::Ordinary);
    }
}
