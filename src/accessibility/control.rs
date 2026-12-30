//! Which kind of control a screen reader is told an element is, and what
//! it may do with it.

use super::Held;
use crate::strings::Text;
use crate::ui::Role;

/// The control types of UI Automation that the kit has a use for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Control {
    Pane,
    Text,
    Image,
    Group,
    Button,
    Slider,
    /// One choice of a [`Control::Tab`].
    TabItem,
    /// A row of choices of which one is selected.
    Tab,
    List,
    ListItem,
    ProgressBar,
    Edit,
    ToolTip,
}

impl Control {
    /// The control type for an element of `role`.
    ///
    /// A header is text with a heading level: the header control type of
    /// UI Automation is the header of a table column. A switch is a button
    /// that can be toggled, as it is everywhere else in Windows. A scroll
    /// area is a pane here; the tree makes it a list when it holds rows. A
    /// grid of tiles is a list too: its rows and columns follow from the
    /// width of the panel and mean nothing.
    pub const fn of(role: Role) -> Self {
        match role {
            Role::Text | Role::Header | Role::Status => Self::Text,
            Role::Image => Self::Image,
            Role::Group => Self::Group,
            Role::Button | Role::Switch => Self::Button,
            Role::Slider => Self::Slider,
            Role::Tab => Self::TabItem,
            Role::TabList => Self::Tab,
            Role::List | Role::Grid => Self::List,
            Role::ListItem => Self::ListItem,
            Role::Progress => Self::ProgressBar,
            Role::TextField => Self::Edit,
            Role::Viewport | Role::ScrollArea => Self::Pane,
            Role::Tooltip => Self::ToolTip,
        }
    }
}

/// Something a client can do with a node, or ask of it, beyond reading
/// its name: a control pattern of UI Automation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pattern {
    /// Press it.
    Invoke,
    /// Turn it on or off, and read which it is.
    Toggle,
    /// Read its text, and replace it.
    Value,
    /// Read its number and the ends it lies between, and set it.
    RangeValue,
    /// Read whether it is the chosen one of its set, and choose it.
    SelectionItem,
    /// Read which of its children is chosen.
    Selection,
    /// Scroll until it shows.
    ScrollItem,
}

impl Pattern {
    pub const ALL: [Self; 7] = [
        Self::Invoke,
        Self::Toggle,
        Self::Value,
        Self::RangeValue,
        Self::SelectionItem,
        Self::Selection,
        Self::ScrollItem,
    ];

    const fn bit(self) -> u8 {
        1 << self as u8
    }
}

/// The patterns of one node.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Patterns(u8);

impl Patterns {
    pub const NONE: Self = Self(0);

    pub const fn has(self, pattern: Pattern) -> bool {
        self.0 & pattern.bit() != 0
    }

    pub const fn with(self, pattern: Pattern) -> Self {
        Self(self.0 | pattern.bit())
    }

    const fn with_if(self, pattern: Pattern, wanted: bool) -> Self {
        if wanted { self.with(pattern) } else { self }
    }

    /// The patterns of an element of `role` that is shown as `control` and
    /// holds `held`. `scrolled` says that it lies in a scroll area.
    ///
    /// A button that stays in or out is toggled, not pressed: UI Automation
    /// wants one of the two, so a client knows which state it leaves. A row
    /// can be pressed and can be chosen, and those are different things. A
    /// progress bar that only shows that something is busy has no number. A
    /// viewport only moves with the arrow keys and the pointer: it shows a
    /// picture, and a part of a picture is nothing to a screen reader.
    pub const fn of(role: Role, control: Control, held: &Held, scrolled: bool) -> Self {
        let toggles = matches!(held, Held::Toggle(_));
        let own = match role {
            Role::Button if toggles => Self::NONE.with(Pattern::Toggle),
            Role::Button => Self::NONE.with(Pattern::Invoke),
            Role::Switch => Self::NONE.with(Pattern::Toggle),
            Role::Slider => Self::NONE.with(Pattern::RangeValue),
            Role::Progress => {
                Self::NONE.with_if(Pattern::RangeValue, matches!(held, Held::Range { .. }))
            }
            Role::Tab => Self::NONE.with(Pattern::SelectionItem),
            Role::ListItem => Self::NONE
                .with(Pattern::Invoke)
                .with(Pattern::SelectionItem),
            Role::TextField => Self::NONE.with(Pattern::Value),
            Role::TabList | Role::List | Role::Grid => Self::NONE.with(Pattern::Selection),
            Role::ScrollArea => {
                Self::NONE.with_if(Pattern::Selection, matches!(control, Control::List))
            }
            Role::Text
            | Role::Header
            | Role::Image
            | Role::Group
            | Role::Viewport
            | Role::Tooltip
            | Role::Status => Self::NONE,
        };
        own.with_if(Pattern::ScrollItem, scrolled)
    }
}

/// What a screen reader says for a control that a page gave no name and
/// no tooltip. Only controls the keyboard can reach have one: for them
/// silence is worse than a plain word.
pub const fn spare_name(role: Role) -> Option<Text> {
    match role {
        Role::Button => Some(Text::ReaderButton),
        Role::Switch => Some(Text::ReaderSwitch),
        Role::Slider => Some(Text::ReaderSlider),
        Role::Tab => Some(Text::ReaderTab),
        Role::ListItem => Some(Text::ReaderItem),
        Role::TextField => Some(Text::ReaderField),
        Role::Viewport => Some(Text::ReaderPicture),
        Role::Text
        | Role::Header
        | Role::Image
        | Role::Group
        | Role::TabList
        | Role::List
        | Role::Grid
        | Role::Progress
        | Role::ScrollArea
        | Role::Tooltip
        | Role::Status => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every role there is. The match fails to compile when a role is
    /// added, which is the moment to give it a control type here.
    const ROLES: [Role; 18] = [
        Role::Text,
        Role::Header,
        Role::Image,
        Role::Group,
        Role::Button,
        Role::Switch,
        Role::Slider,
        Role::Tab,
        Role::TabList,
        Role::List,
        Role::Grid,
        Role::ListItem,
        Role::Progress,
        Role::TextField,
        Role::Viewport,
        Role::ScrollArea,
        Role::Tooltip,
        Role::Status,
    ];

    const RANGE: Held = Held::Range {
        now: 0.5,
        min: 0.0,
        max: 1.0,
        step: 0.0,
    };

    /// What an element of `role` holds when a page draws it as usual.
    fn usual(role: Role) -> Held {
        match role {
            Role::Switch => Held::Toggle(true),
            Role::Slider | Role::Progress => RANGE,
            Role::TextField => Held::Text(String::new()),
            _ => Held::Nothing,
        }
    }

    fn of(role: Role) -> Patterns {
        Patterns::of(role, Control::of(role), &usual(role), false)
    }

    #[test]
    fn every_role_is_listed_once() {
        for (at, role) in ROLES.iter().enumerate() {
            assert!(!ROLES[..at].contains(role), "{role:?}");
        }
    }

    #[test]
    fn every_role_has_the_patterns_its_control_type_must_have() {
        for role in ROLES {
            let patterns = of(role);
            let has = |pattern| patterns.has(pattern);
            // What the control type pages of UI Automation require.
            let complete = match Control::of(role) {
                Control::Button => has(Pattern::Invoke) != has(Pattern::Toggle),
                Control::Slider | Control::ProgressBar => has(Pattern::RangeValue),
                Control::TabItem | Control::ListItem => has(Pattern::SelectionItem),
                Control::Tab | Control::List => has(Pattern::Selection),
                Control::Edit => has(Pattern::Value),
                Control::Pane
                | Control::Text
                | Control::Image
                | Control::Group
                | Control::ToolTip => patterns == Patterns::NONE,
            };
            assert!(complete, "{role:?} has {patterns:?}");
        }
    }

    #[test]
    fn everything_the_keyboard_reaches_can_be_operated_and_named() {
        for role in ROLES {
            let patterns = of(role);
            let operable = Pattern::ALL.iter().any(|&pattern| patterns.has(pattern));
            if role.is_interactive() && role != Role::Viewport {
                assert!(operable, "{role:?}");
            }
            assert_eq!(
                spare_name(role).is_some(),
                role.is_interactive(),
                "{role:?}"
            );
        }
    }

    #[test]
    fn a_button_that_stays_in_is_toggled_and_not_pressed() {
        let held = Held::Toggle(false);
        let patterns = Patterns::of(Role::Button, Control::Button, &held, false);
        assert!(patterns.has(Pattern::Toggle));
        assert!(!patterns.has(Pattern::Invoke));
    }

    #[test]
    fn a_row_is_pressed_and_chosen() {
        let patterns = of(Role::ListItem);
        assert!(patterns.has(Pattern::Invoke));
        assert!(patterns.has(Pattern::SelectionItem));
    }

    #[test]
    fn a_busy_progress_bar_has_no_number() {
        let patterns = Patterns::of(Role::Progress, Control::ProgressBar, &Held::Nothing, false);
        assert_eq!(patterns, Patterns::NONE);
    }

    #[test]
    fn a_scroll_area_with_rows_says_which_is_chosen() {
        let held = Held::Nothing;
        let list = Patterns::of(Role::ScrollArea, Control::List, &held, false);
        assert!(list.has(Pattern::Selection));
        let pane = Patterns::of(Role::ScrollArea, Control::Pane, &held, false);
        assert_eq!(pane, Patterns::NONE);
    }

    #[test]
    fn anything_in_a_scroll_area_can_be_scrolled_to() {
        for role in ROLES {
            let patterns = Patterns::of(role, Control::of(role), &usual(role), true);
            assert!(patterns.has(Pattern::ScrollItem), "{role:?}");
            assert!(!of(role).has(Pattern::ScrollItem), "{role:?}");
        }
    }
}
