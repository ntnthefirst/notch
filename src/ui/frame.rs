//! One frame of the panel as plain data: what is on it, where, and in
//! what state.
//!
//! Drawing an element also records it here. The pointer and the keyboard
//! are resolved against this list, and it is all a screen reader needs to
//! be told, so what can be seen, what can be clicked and what is announced
//! cannot drift apart.

use std::fmt;

use super::Id;
use crate::geometry::{Point, Rect};

/// What stands between words that are shown apart and told as one.
const PAUSE: &str = ", ";

/// What kind of thing an element is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    /// Words that only inform.
    Text,
    /// Words that name what follows.
    Header,
    Image,
    /// Elements that belong together without being a list or a tab row.
    Group,
    /// Does something when activated. With a [`Value::Toggle`] it stays
    /// in or out.
    Button,
    Switch,
    Slider,
    /// One of the choices of a [`Role::TabList`].
    Tab,
    /// A segmented control: exactly one of its tabs is selected.
    TabList,
    List,
    /// A list whose items stand in rows and columns: the arrow keys go
    /// where they point.
    Grid,
    ListItem,
    /// Shows how far something is; cannot be changed.
    Progress,
    TextField,
    /// A view on something larger than its frame, moved by dragging it.
    Viewport,
    ScrollArea,
    Tooltip,
    /// A sentence about the state of a whole zone: empty, loading, failed.
    Status,
}

impl Role {
    /// Whether the pointer and the keyboard can use elements of this kind.
    pub const fn is_interactive(self) -> bool {
        matches!(
            self,
            Self::Button
                | Self::Switch
                | Self::Slider
                | Self::Tab
                | Self::ListItem
                | Self::TextField
                | Self::Viewport
        )
    }

    /// Whether the children of an element of this kind share one stop for
    /// the Tab key, with the arrow keys moving between them.
    pub const fn is_roving(self) -> bool {
        matches!(self, Self::TabList | Self::List | Self::Grid)
    }
}

/// What an element currently holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    None,
    /// On or off, in or out.
    Toggle(bool),
    /// A number between two ends. A `step` of zero means any value.
    Range {
        now: f32,
        min: f32,
        max: f32,
        step: f32,
    },
    /// A text field. The text itself stays with its owner, who is asked
    /// for it by id: a frame is made anew many times a second and must not
    /// copy a whole note each time. Offsets are bytes.
    Text {
        len: usize,
        caret: usize,
        anchor: usize,
    },
    /// A field whose text is a secret, such as a calendar link. It is
    /// never asked for: only whether something is filled in is known.
    Secret {
        filled: bool,
    },
}

/// Where a string of an element lies in the text of its frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Span {
    start: usize,
    end: usize,
}

/// One thing on the panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Element {
    pub id: Id,
    pub role: Role,
    /// Where it is, in DIPs from the top-left corner of the panel.
    pub rect: Rect,
    /// The part of it that shows: less than `rect`, or nothing, when a
    /// scroll area cuts it off. Only this part takes the pointer.
    pub visible: Rect,
    pub disabled: bool,
    /// Chosen: the current tab, a picked row, a chip that is on.
    pub selected: bool,
    pub value: Value,
    /// The list, tab row or scroll area it is part of.
    pub parent: Option<Id>,
    /// Its place among its siblings, from zero, and how many there are.
    pub position: Option<(u32, u32)>,
    /// Enter and Space use it only once the user has moved to it with the
    /// keyboard: see [`Adding::guarded`].
    pub guarded: bool,
    /// The keyboard never goes to it: see [`Adding::aside`].
    pub aside: bool,
    name: Span,
    detail: Span,
    also: Span,
}

impl Element {
    /// Whether the pointer and the keyboard can use it right now.
    pub fn is_usable(&self) -> bool {
        self.role.is_interactive() && !self.disabled
    }
}

/// Everything on the panel in one frame, in the order it was drawn: later
/// elements lie on top of earlier ones.
#[derive(Default)]
pub struct Frame {
    elements: Vec<Element>,
    /// The words of all elements, one after the other.
    text: String,
    clips: Vec<Rect>,
    parents: Vec<Id>,
}

impl Frame {
    /// Empties the frame for the next one. The memory is kept, so filling
    /// it again asks for none.
    pub fn clear(&mut self) {
        self.elements.clear();
        self.text.clear();
        self.clips.clear();
        self.parents.clear();
    }

    /// Records an element. What it is called and what it holds is added
    /// with the methods of the result.
    pub fn add(&mut self, id: Id, role: Role, rect: Rect) -> Adding<'_> {
        let visible = match self.clips.last() {
            Some(clip) => rect.intersection(clip),
            None => rect,
        };
        self.elements.push(Element {
            id,
            role,
            rect,
            visible,
            disabled: false,
            selected: false,
            value: Value::None,
            parent: self.parents.last().copied(),
            position: None,
            guarded: false,
            aside: false,
            name: Span::default(),
            detail: Span::default(),
            also: Span::default(),
        });
        Adding { frame: self }
    }

    /// Makes the elements added from now on children of `parent`, until
    /// [`Frame::close`].
    pub fn open(&mut self, parent: Id) {
        self.parents.push(parent);
    }

    pub fn close(&mut self) {
        self.parents.pop();
    }

    /// Cuts the elements added from now on off at `rect`, and at every cut
    /// already in force, until [`Frame::unclip`].
    pub fn clip(&mut self, rect: Rect) {
        let rect = match self.clips.last() {
            Some(outer) => rect.intersection(outer),
            None => rect,
        };
        self.clips.push(rect);
    }

    pub fn unclip(&mut self) {
        self.clips.pop();
    }

    pub fn elements(&self) -> &[Element] {
        &self.elements
    }

    pub fn get(&self, id: Id) -> Option<&Element> {
        self.elements.iter().find(|element| element.id == id)
    }

    /// What an element is called: what a screen reader says for it.
    pub fn name(&self, element: &Element) -> &str {
        self.span(element.name)
    }

    /// What more there is to say about it: shown as its tooltip.
    pub fn detail(&self, element: &Element) -> &str {
        self.span(element.detail)
    }

    /// What it shows besides its name, such as the second line and the
    /// value of a row. Whoever cannot see it has to be told.
    pub fn also(&self, element: &Element) -> &str {
        self.span(element.also)
    }

    fn span(&self, span: Span) -> &str {
        self.text.get(span.start..span.end).unwrap_or_default()
    }

    /// The element the pointer is on at `point`: the topmost one that can
    /// be used at all. A disabled control counts, so a click on it does not
    /// fall through to what lies below.
    pub fn hit(&self, point: Point) -> Option<&Element> {
        self.topmost(point, |element| element.role.is_interactive())
    }

    /// The scroll area a turn of the wheel at `point` is meant for.
    pub fn scroll_area_at(&self, point: Point) -> Option<&Element> {
        self.topmost(point, |element| element.role == Role::ScrollArea)
    }

    fn topmost(&self, point: Point, wanted: impl Fn(&Element) -> bool) -> Option<&Element> {
        self.elements
            .iter()
            .rev()
            .find(|element| wanted(element) && element.visible.contains(point))
    }

    /// The elements that are part of `parent`, in the order they were
    /// drawn.
    pub fn children(&self, parent: Id) -> impl Iterator<Item = &Element> {
        self.elements
            .iter()
            .filter(move |element| element.parent == Some(parent))
    }

    fn store(&mut self, text: &str) -> Span {
        let start = self.text.len();
        self.text.push_str(text);
        Span {
            start,
            end: self.text.len(),
        }
    }
}

impl fmt::Debug for Frame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Names can be the title of a note or the sender of a message:
        // they stay out of anything that may end up in a log.
        f.debug_struct("Frame")
            .field("elements", &self.elements.len())
            .finish()
    }
}

/// The element that was just added to a frame, for filling in the rest.
pub struct Adding<'a> {
    frame: &'a mut Frame,
}

impl Adding<'_> {
    fn set(self, change: impl FnOnce(&mut Element)) -> Self {
        if let Some(element) = self.frame.elements.last_mut() {
            change(element);
        }
        self
    }

    pub fn name(self, name: &str) -> Self {
        let span = self.frame.store(name);
        self.set(|element| element.name = span)
    }

    pub fn detail(self, detail: &str) -> Self {
        let span = self.frame.store(detail);
        self.set(|element| element.detail = span)
    }

    /// The other words it shows, in the order they are read. Empty ones
    /// are left out.
    pub fn also(self, words: &[&str]) -> Self {
        let start = self.frame.text.len();
        for words in words.iter().filter(|words| !words.is_empty()) {
            if self.frame.text.len() > start {
                self.frame.text.push_str(PAUSE);
            }
            self.frame.text.push_str(words);
        }
        let end = self.frame.text.len();
        self.set(|element| element.also = Span { start, end })
    }

    pub fn value(self, value: Value) -> Self {
        self.set(|element| element.value = value)
    }

    pub fn disabled(self, disabled: bool) -> Self {
        self.set(|element| element.disabled = disabled)
    }

    pub fn selected(self, selected: bool) -> Self {
        self.set(|element| element.selected = selected)
    }

    /// For an element that gives permission to something: a key uses it
    /// only while its focus ring shows. Focus that a press left behind,
    /// also one that was dragged off, does not count.
    pub fn guarded(self) -> Self {
        self.set(|element| element.guarded = true)
    }

    /// For a button that belongs to the window and not to the page, as the
    /// ones that close and maximise it: the Tab key and the arrow keys
    /// pass it by, and a click leaves the keyboard where it was. Windows
    /// has keys of its own for what it does.
    pub fn aside(self) -> Self {
        self.set(|element| element.aside = true)
    }

    /// Its place among its siblings, counted from zero, out of `count`.
    pub fn position(self, index: usize, count: usize) -> Self {
        let narrow = |number: usize| u32::try_from(number).unwrap_or(u32::MAX);
        self.set(|element| element.position = Some((narrow(index), narrow(count))))
    }
}

#[cfg(test)]
mod tests;
