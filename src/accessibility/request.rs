//! What a screen reader asks for, as something the panel can already do.
//!
//! Every wish ends in the same [`Action`] a click or a key ends in, or in
//! one of three things only the window can do. A page cannot tell who
//! pressed its button, and has nothing to add for screen readers.

use std::fmt;

use super::{Held, Key, Node, Pattern, Tree};
use crate::theme::accessibility::TEXT_SET_MOST;
use crate::ui::interaction::snap_to_step;
use crate::ui::{Action, Id, Role};

/// What a client wants of one node.
#[derive(Clone, Copy, PartialEq)]
pub enum Ask<'a> {
    Press,
    Toggle,
    /// Make it the chosen one of its set.
    Choose,
    /// Set its number.
    Set(f64),
    /// Replace its text.
    Write(&'a str),
    /// Put the keyboard on it.
    Focus,
    /// Scroll until it shows.
    Show,
}

/// What the window has to carry out.
#[derive(Clone, PartialEq)]
pub enum Request {
    /// Hand this to the page, as if the user had clicked or used a key.
    Act(Action),
    /// Put the keyboard on this element.
    Focus(Id),
    /// Replace all of the text of this field, as if it was typed.
    Type { id: Id, text: String },
    /// Scroll the area this element lies in until it shows.
    Reveal(Id),
}

impl fmt::Debug for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Act(action) => f.debug_tuple("Act").field(action).finish(),
            Self::Focus(id) => f.debug_tuple("Focus").field(id).finish(),
            // What goes into a field can be private.
            Self::Type { id, text } => {
                write!(f, "Type({id:?}, {} bytes)", text.len())
            }
            Self::Reveal(id) => f.debug_tuple("Reveal").field(id).finish(),
        }
    }
}

/// Why a client does not get what it asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The node is no longer on the panel.
    Gone,
    /// It is there but cannot be used now.
    Disabled,
    /// Nodes like this one cannot do that.
    Unsupported,
    /// They can, but not with this number or this much text.
    Invalid,
}

impl Tree {
    /// What the panel has to do for a client that asks this of the node
    /// with `key`; `None` when it is that way already.
    pub fn ask(&self, key: Key, ask: Ask<'_>) -> Result<Option<Request>, Refusal> {
        let node = self.node(key).ok_or(Refusal::Gone)?;
        if !can(node, ask) {
            return Err(Refusal::Unsupported);
        }
        // Something that is greyed out can still be brought into view.
        if !node.enabled && ask != Ask::Show {
            return Err(Refusal::Disabled);
        }
        match ask {
            // A click on what is chosen can undo the choice, which is not
            // what someone who asks to choose it means.
            Ask::Choose if node.selected => Ok(None),
            Ask::Press | Ask::Toggle | Ask::Choose => {
                Ok(Some(Request::Act(Action::Activate(key.id))))
            }
            Ask::Set(value) => adjust(node, value).map(Some),
            Ask::Write(text) if text.encode_utf16().count() > TEXT_SET_MOST => {
                Err(Refusal::Invalid)
            }
            Ask::Write(text) => Ok(Some(Request::Type {
                id: key.id,
                text: text.to_owned(),
            })),
            Ask::Focus => Ok(Some(Request::Focus(key.id))),
            Ask::Show => Ok(Some(Request::Reveal(key.id))),
        }
    }
}

/// Whether nodes like `node` can do this at all.
fn can(node: &Node, ask: Ask<'_>) -> bool {
    let has = |pattern| node.patterns.has(pattern);
    match ask {
        Ask::Press => has(Pattern::Invoke),
        Ask::Toggle => has(Pattern::Toggle),
        Ask::Choose => has(Pattern::SelectionItem),
        // A progress bar has a number to read, not to set.
        Ask::Set(_) => has(Pattern::RangeValue) && node.role == Role::Slider,
        Ask::Write(_) => has(Pattern::Value),
        Ask::Focus => node.role.is_interactive(),
        Ask::Show => has(Pattern::ScrollItem),
    }
}

/// The slider moved to `value`, on its nearest step, as letting go of it
/// there would.
fn adjust(node: &Node, value: f64) -> Result<Request, Refusal> {
    let Held::Range { min, max, step, .. } = node.held else {
        return Err(Refusal::Unsupported);
    };
    if !(min..=max).contains(&value) {
        return Err(Refusal::Invalid);
    }
    let value = snap_to_step(value as f32, min as f32, max as f32, step as f32);
    Ok(Request::Act(Action::Adjust {
        id: node.key.id,
        value,
        done: true,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accessibility::testing::{
        CLIPS, DELETE, FIELD, LIST, LOADED, MUTE, NOTES, PIN, SAVE, TITLE, VOLUME, open, page, row,
    };

    fn ask(key: Key, ask: Ask<'_>) -> Result<Option<Request>, Refusal> {
        open(&page()).ask(key, ask)
    }

    fn activate(key: Key) -> Result<Option<Request>, Refusal> {
        Ok(Some(Request::Act(Action::Activate(key.id))))
    }

    #[test]
    fn pressing_toggling_and_choosing_are_a_click() {
        assert_eq!(ask(SAVE, Ask::Press), activate(SAVE));
        assert_eq!(ask(row(0), Ask::Press), activate(row(0)));
        assert_eq!(ask(MUTE, Ask::Toggle), activate(MUTE));
        assert_eq!(ask(PIN, Ask::Toggle), activate(PIN));
        assert_eq!(ask(CLIPS, Ask::Choose), activate(CLIPS));
        assert_eq!(ask(row(0), Ask::Choose), activate(row(0)));
    }

    #[test]
    fn choosing_what_is_chosen_changes_nothing() {
        assert_eq!(ask(NOTES, Ask::Choose), Ok(None));
        assert_eq!(ask(row(1), Ask::Choose), Ok(None));
        // Pressing it is a click all the same.
        assert_eq!(ask(row(1), Ask::Press), activate(row(1)));
    }

    #[test]
    fn a_slider_goes_to_the_nearest_step_within_its_ends() {
        let set = |value| ask(VOLUME, Ask::Set(value));
        let to = |value| {
            Ok(Some(Request::Act(Action::Adjust {
                id: VOLUME.id,
                value,
                done: true,
            })))
        };
        assert_eq!(set(62.0), to(60.0));
        assert_eq!(set(0.0), to(0.0));
        assert_eq!(set(100.0), to(100.0));
        for value in [-0.1, 100.1, f64::NAN, f64::INFINITY] {
            assert_eq!(set(value), Err(Refusal::Invalid), "{value}");
        }
        // A progress bar can only be read.
        assert_eq!(ask(LOADED, Ask::Set(0.5)), Err(Refusal::Unsupported));
    }

    #[test]
    fn a_field_takes_text_up_to_a_length() {
        let write = |text: &str| ask(FIELD, Ask::Write(text));
        let typed = |text: &str| {
            Ok(Some(Request::Type {
                id: FIELD.id,
                text: text.to_owned(),
            }))
        };
        assert_eq!(write("Kaas"), typed("Kaas"));
        assert_eq!(write(""), typed(""));
        let most = "a".repeat(TEXT_SET_MOST);
        assert_eq!(write(&most), typed(&most));
        assert_eq!(write(&format!("{most}a")), Err(Refusal::Invalid));
        // A sign outside the first plane counts for two.
        let wide = "\u{1F600}".repeat(TEXT_SET_MOST / 2 + 1);
        assert_eq!(write(&wide), Err(Refusal::Invalid));
    }

    #[test]
    fn the_keyboard_and_the_view_go_to_a_node() {
        assert_eq!(ask(SAVE, Ask::Focus), Ok(Some(Request::Focus(SAVE.id))));
        assert_eq!(ask(TITLE, Ask::Focus), Err(Refusal::Unsupported));
        let below = row(2);
        assert_eq!(ask(below, Ask::Show), Ok(Some(Request::Reveal(below.id))));
        assert_eq!(ask(SAVE, Ask::Show), Err(Refusal::Unsupported));
    }

    #[test]
    fn what_is_greyed_out_cannot_be_used() {
        assert_eq!(ask(DELETE, Ask::Press), Err(Refusal::Disabled));
        assert_eq!(ask(DELETE, Ask::Focus), Err(Refusal::Disabled));
        // What it could never do is said first.
        assert_eq!(ask(DELETE, Ask::Toggle), Err(Refusal::Unsupported));
    }

    #[test]
    fn a_disabled_row_can_still_be_brought_into_view() {
        let mut frame = crate::ui::Frame::default();
        let rect = crate::geometry::Rect::new(0.0, 0.0, 100.0, 40.0);
        frame.add(LIST.id, Role::ScrollArea, rect);
        frame.open(LIST.id);
        frame
            .add(row(0).id, Role::ListItem, rect)
            .name("Tandarts")
            .disabled(true);
        let tree = open(&frame);
        let shown = Request::Reveal(row(0).id);
        assert_eq!(tree.ask(row(0), Ask::Show), Ok(Some(shown)));
        assert_eq!(tree.ask(row(0), Ask::Press), Err(Refusal::Disabled));
    }

    #[test]
    fn what_is_gone_is_gone() {
        for wish in [Ask::Press, Ask::Set(1.0), Ask::Write("a"), Ask::Focus] {
            assert_eq!(Tree::hidden().ask(SAVE, wish), Err(Refusal::Gone));
        }
    }

    #[test]
    fn what_a_request_types_is_not_printed() {
        let request = ask(FIELD, Ask::Write("geheim")).unwrap();
        assert!(!format!("{request:?}").contains("geheim"));
    }
}
