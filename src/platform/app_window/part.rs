//! What Windows is told lies under a pixel of the window. It acts on the
//! answer: it drags the window by its caption, resizes it by its edges, and
//! shows the layouts to snap to at the button that maximises.

use windows::Win32::UI::WindowsAndMessaging::{
    HTCAPTION, HTCLIENT, HTCLOSE, HTMAXBUTTON, HTMINBUTTON, HTTOP, HTTOPLEFT, HTTOPRIGHT,
};

/// A part of what the app draws. The other three edges are outside that,
/// and Windows knows them by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    TopLeft,
    Top,
    TopRight,
    /// Drags the window.
    Caption,
    Minimize,
    Maximize,
    Close,
    /// Everything else, which the window answers itself.
    Inside,
}

impl Part {
    pub(super) const fn code(self) -> u32 {
        match self {
            Self::TopLeft => HTTOPLEFT,
            Self::Top => HTTOP,
            Self::TopRight => HTTOPRIGHT,
            Self::Caption => HTCAPTION,
            Self::Minimize => HTMINBUTTON,
            Self::Maximize => HTMAXBUTTON,
            Self::Close => HTCLOSE,
            Self::Inside => HTCLIENT,
        }
    }
}

/// Whether a message about this part is about one of the three buttons.
pub(super) const fn is_button(code: usize) -> bool {
    matches!(code as u32, HTMINBUTTON | HTMAXBUTTON | HTCLOSE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_three_buttons_are_buttons() {
        for (part, button) in [
            (Part::TopLeft, false),
            (Part::Top, false),
            (Part::TopRight, false),
            (Part::Caption, false),
            (Part::Minimize, true),
            (Part::Maximize, true),
            (Part::Close, true),
            (Part::Inside, false),
        ] {
            assert_eq!(is_button(part.code() as usize), button, "{part:?}");
        }
    }
}
