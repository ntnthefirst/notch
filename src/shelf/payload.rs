//! What a drag brings to the panel, and what the panel answers.
//!
//! These are the plain values that pass between the Windows side of drag
//! and drop and the logic that decides what a drop means.

use std::fmt;
use std::path::PathBuf;

/// What is known about a drag when it enters the panel.
#[derive(Clone, PartialEq, Eq)]
pub enum Offer {
    /// Files or folders, by their full paths.
    Files(Vec<PathBuf>),
    /// Selected text. It is only read when it is dropped.
    Text,
}

/// What was dropped.
#[derive(Clone, PartialEq, Eq)]
pub enum Payload {
    Files(Vec<PathBuf>),
    Text(String),
}

// Dropped text is the start of a note, and paths can be private too, so
// neither may end up in a log through a debug print.
impl fmt::Debug for Offer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Files(paths) => write!(f, "Files({})", paths.len()),
            Self::Text => f.write_str("Text"),
        }
    }
}

impl fmt::Debug for Payload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Files(paths) => write!(f, "Files({})", paths.len()),
            Self::Text(text) => write!(f, "Text({} bytes)", text.len()),
        }
    }
}

/// What the pointer shows during a drag, and what the program the drag
/// came from is told after a drop.
///
/// There is no "move" on purpose. A program that is told its files were
/// moved deletes the originals, and the panel never takes a file away
/// from where it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Feedback {
    /// A drop here does nothing.
    #[default]
    None,
    /// A drop here makes something new out of what is dragged.
    Copy,
    /// A drop here only remembers where the dragged files are.
    Link,
}

/// What the program a drag came from permits a drop to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Allowed {
    pub copy: bool,
    pub link: bool,
}

impl Feedback {
    /// This answer, or the nearest one the source permits. Copy and link
    /// stand in for each other, as both leave the original alone. A source
    /// that permits neither, one that only lets its files be moved, gets
    /// a refusal.
    pub const fn within(self, allowed: Allowed) -> Self {
        match (self, allowed.copy, allowed.link) {
            (Self::None, _, _) | (_, false, false) => Self::None,
            (Self::Copy, true, _) | (Self::Link, true, false) => Self::Copy,
            (Self::Link, _, true) | (Self::Copy, false, true) => Self::Link,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    const fn allowed(copy: bool, link: bool) -> Allowed {
        Allowed { copy, link }
    }

    #[test]
    fn a_permitted_answer_stays_as_it_is() {
        assert_eq!(Feedback::Copy.within(allowed(true, true)), Feedback::Copy);
        assert_eq!(Feedback::Link.within(allowed(true, true)), Feedback::Link);
        assert_eq!(Feedback::Copy.within(allowed(true, false)), Feedback::Copy);
        assert_eq!(Feedback::Link.within(allowed(false, true)), Feedback::Link);
    }

    #[test]
    fn copy_and_link_stand_in_for_each_other() {
        assert_eq!(Feedback::Link.within(allowed(true, false)), Feedback::Copy);
        assert_eq!(Feedback::Copy.within(allowed(false, true)), Feedback::Link);
    }

    #[test]
    fn a_source_that_only_permits_a_move_is_refused() {
        assert_eq!(Feedback::Copy.within(allowed(false, false)), Feedback::None);
        assert_eq!(Feedback::Link.within(allowed(false, false)), Feedback::None);
    }

    #[test]
    fn a_refusal_stays_a_refusal() {
        for copy in [false, true] {
            for link in [false, true] {
                assert_eq!(Feedback::None.within(allowed(copy, link)), Feedback::None);
            }
        }
    }

    #[test]
    fn debug_output_holds_no_content() {
        let secret = "C:\\Users\\someone\\secret plans.txt";
        let files = vec![PathBuf::from(secret)];
        let shown = [
            format!("{:?}", Offer::Files(files.clone())),
            format!("{:?}", Payload::Files(files)),
            format!("{:?}", Payload::Text(secret.to_owned())),
        ];
        for text in shown {
            assert!(!text.contains("secret"), "{text}");
            assert!(!text.contains("someone"), "{text}");
        }
        assert_eq!(format!("{:?}", Offer::Text), "Text");
    }
}
