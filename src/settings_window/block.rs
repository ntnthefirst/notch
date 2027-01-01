//! What a section is made of, as plain data: headings, sentences and rows
//! in cards. A section only says what is there; [`super::column`] finds
//! the room for it and draws it.

use crate::icons::Icon;
use crate::settings::home::{self, PLACES};
use crate::ui::{Emphasis, Id, Tone};

/// A button of a row.
#[derive(Clone, Debug)]
pub(super) struct Press {
    pub(super) id: Id,
    pub(super) label: String,
    /// Drawn in place of the label, which then names it.
    pub(super) icon: Option<Icon>,
    pub(super) emphasis: Emphasis,
    pub(super) disabled: bool,
    pub(super) toggled: Option<bool>,
}

impl Press {
    pub(super) fn new(id: Id, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
            icon: None,
            emphasis: Emphasis::Plain,
            disabled: false,
            toggled: None,
        }
    }

    pub(super) fn icon(self, icon: Icon) -> Self {
        Self {
            icon: Some(icon),
            ..self
        }
    }

    pub(super) fn emphasis(self, emphasis: Emphasis) -> Self {
        Self { emphasis, ..self }
    }

    pub(super) fn disabled(self, disabled: bool) -> Self {
        Self { disabled, ..self }
    }

    pub(super) fn toggled(self, toggled: bool) -> Self {
        Self {
            toggled: Some(toggled),
            ..self
        }
    }
}

/// One control at the end of a row.
#[derive(Clone, Debug)]
pub(super) enum Widget {
    Press(Press),
    Switch {
        id: Id,
        name: String,
        on: bool,
        disabled: bool,
    },
}

#[derive(Clone, Debug, Default)]
pub(super) enum Control {
    #[default]
    None,
    /// Words that cannot be changed.
    Value(String),
    Widgets(Vec<Widget>),
    /// A segmented control; segment `n` is `id.item(n)`.
    Choice {
        id: Id,
        labels: Vec<String>,
        chosen: usize,
    },
}

/// What stands before the words of a row.
#[derive(Clone, Debug, Default)]
pub(super) enum Lead {
    #[default]
    None,
    /// The colour of a calendar, by its number.
    Dot(u8),
    /// A handle to drag the row by.
    Handle { id: Id, name: String },
}

/// What takes a whole line under the words of a row.
#[derive(Clone, Debug)]
pub(super) enum Below {
    Field {
        id: Id,
        name: String,
        placeholder: String,
    },
    /// The colours of the calendars; colour `n` is `id.item(n)`.
    Swatches { id: Id, chosen: u8, name: String },
    /// What the bubble can be filled with, by name; the one at `n` is
    /// `id.item(n)`.
    Bubbles {
        id: Id,
        chosen: usize,
        names: Vec<String>,
    },
    /// How far something is, from 0 to 1.
    Progress { id: Id, name: String, part: f32 },
    /// A drawing of the home page with what is in its places.
    Zones {
        id: Id,
        places: [home::Widget; PLACES],
        names: [String; PLACES],
    },
}

#[derive(Clone, Debug)]
pub(super) struct Line {
    pub(super) key: Id,
    pub(super) title: String,
    pub(super) note: String,
    pub(super) note_tone: Tone,
    pub(super) lead: Lead,
    pub(super) control: Control,
    pub(super) below: Vec<Below>,
}

impl Line {
    pub(super) fn new(key: Id, title: impl Into<String>) -> Self {
        Self {
            key,
            title: title.into(),
            note: String::new(),
            note_tone: Tone::Secondary,
            lead: Lead::None,
            control: Control::None,
            below: Vec::new(),
        }
    }

    pub(super) fn note(self, note: impl Into<String>) -> Self {
        Self {
            note: note.into(),
            ..self
        }
    }

    pub(super) fn warn(self, note: impl Into<String>) -> Self {
        Self {
            note: note.into(),
            note_tone: Tone::Warning,
            ..self
        }
    }

    pub(super) fn lead(self, lead: Lead) -> Self {
        Self { lead, ..self }
    }

    pub(super) fn control(self, control: Control) -> Self {
        Self { control, ..self }
    }

    pub(super) fn below(mut self, below: Below) -> Self {
        self.below.push(below);
        self
    }

    pub(super) fn switch(self, id: Id, on: bool, disabled: bool) -> Self {
        let name = self.title.clone();
        self.control(Control::Widgets(vec![Widget::Switch {
            id,
            name,
            on,
            disabled,
        }]))
    }

    pub(super) fn buttons(self, buttons: Vec<Press>) -> Self {
        self.control(Control::Widgets(
            buttons.into_iter().map(Widget::Press).collect(),
        ))
    }
}

/// One piece of a column.
#[derive(Clone, Debug)]
pub(super) enum Block {
    /// The name of the card below it.
    Head(String),
    /// A row. Rows that follow each other share a card.
    Line(Box<Line>),
    /// A sentence that stands by itself.
    Text { key: Id, text: String, tone: Tone },
}

impl From<Line> for Block {
    fn from(line: Line) -> Self {
        Self::Line(Box::new(line))
    }
}
