//! The panel as a tree of nodes, copied out of one frame.

use std::collections::HashMap;
use std::fmt;

use super::control::spare_name;
use super::{Control, Held, Key, Node, Patterns, PixelRect};
use crate::geometry::Rect;
use crate::reveal::Target;
use crate::strings::{Lang, Text};
use crate::ui::{Element, Frame, Id, Role, Value};

/// What a frame does not say about the panel it was drawn for.
pub struct View<'a> {
    /// What the panel shows. A hidden panel has no nodes at all.
    pub shown: Target,
    pub lang: Lang,
    /// Where the corner is that the frame counts from, on the screen and
    /// in pixels: the top-left corner of the window.
    pub origin: (i32, i32),
    /// Where the panel itself lies in the frame, in DIPs. The window is
    /// larger than what shows of it.
    pub panel: Rect,
    /// Pixels per DIP.
    pub scale: f32,
    /// The element the keyboard is on, while the panel has the keyboard.
    pub focus: Option<Id>,
    /// The text of a field, from the page that owns it. A frame only
    /// records how long that text is.
    pub text: &'a dyn Fn(Id) -> Option<String>,
}

/// Everything a screen reader can be told about the panel at one moment.
///
/// It is a copy: once built it does not change, and nothing in it points
/// into the page it was built from. The panel itself is the root. It has
/// a name and a place but is not one of the nodes.
#[derive(Clone, PartialEq)]
pub struct Tree {
    shown: Target,
    name: &'static str,
    rect: PixelRect,
    /// Every node, in the order the elements were drawn: a node comes
    /// after the node it is part of.
    nodes: Vec<Node>,
    /// The nodes that lie directly on the panel.
    top: Vec<usize>,
    places: HashMap<Key, usize>,
    focus: Option<usize>,
}

impl Tree {
    /// The key of the node that holds the latest announcement. See
    /// [`Tree::with_news`].
    pub const NEWS: Key = Key::of(NEWS_ID);

    /// The tree of a panel that shows nothing: no nodes, no name, and not
    /// to be found by going through what is on the screen.
    pub fn hidden() -> Self {
        Self {
            shown: Target::Hidden,
            name: "",
            rect: PixelRect::default(),
            nodes: Vec::new(),
            top: Vec::new(),
            places: HashMap::new(),
            focus: None,
        }
    }

    /// The tree for what `frame` recorded.
    ///
    /// Left out are tooltips, whose words are already the help of the
    /// element they belong to, and words and pictures without a name,
    /// which only decorate.
    pub fn build(frame: &Frame, view: &View<'_>) -> Self {
        if view.shown == Target::Hidden {
            return Self::hidden();
        }
        let mut tree = Self {
            shown: view.shown,
            name: root_name(view.shown, view.lang),
            rect: PixelRect::on_screen(view.panel, view.origin, view.scale),
            ..Self::hidden()
        };
        // The latest node with each id: an element is part of the latest
        // one drawn with the id it names as its parent.
        let mut latest: HashMap<Id, usize> = HashMap::new();
        for element in frame.elements() {
            if is_left_out(frame, element) {
                continue;
            }
            let twin = latest.get(&element.id).and_then(|&at| tree.get(at));
            let key = Key {
                id: element.id,
                nth: twin.map_or(0, |twin| twin.key.nth.saturating_add(1)),
            };
            let parent = element
                .parent
                .and_then(|parent| latest.get(&parent).copied());
            latest.insert(element.id, tree.nodes.len());
            tree.push(node(frame, element, view, key, parent));
        }
        tree.settle(view.focus);
        tree
    }

    /// Adds a node, whose parent has to be there already.
    fn push(&mut self, node: Node) {
        let at = self.nodes.len();
        match node.parent.and_then(|parent| self.nodes.get_mut(parent)) {
            Some(parent) => parent.children.push(at),
            None => self.top.push(at),
        }
        self.places.insert(node.key, at);
        self.nodes.push(node);
    }

    /// Fills in what takes the whole tree to know: which scroll areas are
    /// lists, what lies in a scroll area, and where the keyboard is.
    fn settle(&mut self, focus: Option<Id>) {
        let roles: Vec<Role> = self.nodes.iter().map(|node| node.role).collect();
        let has_role = |at: usize, role: Role| roles.get(at) == Some(&role);
        let mut scrolled = vec![false; self.nodes.len()];
        for (at, node) in self.nodes.iter_mut().enumerate() {
            let has_rows = |node: &Node| {
                let mut children = node.children.iter();
                children.any(|&child| has_role(child, Role::ListItem))
            };
            if node.role == Role::ScrollArea && has_rows(node) {
                node.control = Control::List;
            }
            // A node comes after its parent, which is settled by now.
            let inside = node.parent.is_some_and(|parent| {
                has_role(parent, Role::ScrollArea) || scrolled.get(parent) == Some(&true)
            });
            if let Some(flag) = scrolled.get_mut(at) {
                *flag = inside;
            }
            node.patterns = Patterns::of(node.role, node.control, &node.held, inside);
        }
        let holds = |node: &Node| Some(node.key.id) == focus && node.focusable;
        self.focus = self.nodes.iter().position(holds);
        if let Some(node) = self.focus.and_then(|at| self.nodes.get_mut(at)) {
            node.focused = true;
        }
    }

    /// This tree with one more node on the panel, whose name is `words`:
    /// the latest announcement, for a system that can only announce what
    /// is the name of something. The node is found by [`Tree::NEWS`] and
    /// is not something to go to: it has no place on the screen. A hidden
    /// panel gets none.
    pub fn with_news(mut self, words: &str) -> Self {
        if self.shown == Target::Hidden || self.places.contains_key(&Self::NEWS) {
            return self;
        }
        self.push(Node {
            key: Self::NEWS,
            role: Role::Status,
            control: Control::Text,
            kind: "",
            patterns: Patterns::NONE,
            name: words.to_owned(),
            help: String::new(),
            held: Held::Nothing,
            enabled: true,
            focusable: false,
            focused: false,
            selected: false,
            place: None,
            rect: PixelRect::default(),
            offscreen: false,
            live: true,
            parent: None,
            children: Vec::new(),
        });
        self
    }

    /// What the panel shows.
    pub const fn shown(&self) -> Target {
        self.shown
    }

    /// The same tree under another name, for a window that is not the
    /// panel.
    pub fn named(self, name: &'static str) -> Self {
        Self { name, ..self }
    }

    /// What a screen reader calls the panel as a whole.
    pub const fn name(&self) -> &'static str {
        self.name
    }

    /// Where the panel is on the screen.
    pub const fn rect(&self) -> PixelRect {
        self.rect
    }

    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    /// The places of the nodes that lie directly on the panel.
    pub fn top(&self) -> &[usize] {
        &self.top
    }

    pub fn get(&self, at: usize) -> Option<&Node> {
        self.nodes.get(at)
    }

    /// The place of the node with this key, when it is still there.
    pub fn find(&self, key: Key) -> Option<usize> {
        self.places.get(&key).copied()
    }

    pub fn node(&self, key: Key) -> Option<&Node> {
        self.find(key).and_then(|at| self.nodes.get(at))
    }

    /// The place of the node the keyboard is on.
    pub const fn focus(&self) -> Option<usize> {
        self.focus
    }

    /// The nodes that are part of the same thing as the node at `at`, it
    /// included, in the order they were drawn.
    pub fn siblings(&self, at: usize) -> &[usize] {
        match self.nodes.get(at).and_then(|node| node.parent) {
            Some(parent) => self
                .nodes
                .get(parent)
                .map_or(&[], |parent| parent.children.as_slice()),
            None => &self.top,
        }
    }

    /// The sibling drawn right after the node at `at`, or right before it.
    pub fn neighbour(&self, at: usize, after: bool) -> Option<usize> {
        let siblings = self.siblings(at);
        let own = siblings.iter().position(|&sibling| sibling == at)?;
        let other = if after {
            own.checked_add(1)?
        } else {
            own.checked_sub(1)?
        };
        siblings.get(other).copied()
    }

    /// The place of the topmost node at a pixel of the screen.
    pub fn at(&self, x: i32, y: i32) -> Option<usize> {
        self.nodes.iter().rposition(|node| node.rect.contains(x, y))
    }
}

impl fmt::Debug for Tree {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The nodes carry names that may be private; their number is all
        // a log needs.
        f.debug_struct("Tree")
            .field("shown", &self.shown)
            .field("nodes", &self.nodes.len())
            .finish_non_exhaustive()
    }
}

const NEWS_ID: Id = Id::new("accessibility.news");

/// What a screen reader calls the panel while it shows this much.
pub const fn root_name(shown: Target, lang: Lang) -> &'static str {
    match shown {
        Target::Hidden => "",
        Target::Small => Text::ReaderNotch.get(lang),
        Target::Open => Text::ReaderPanel.get(lang),
    }
}

/// Whether an element says nothing a screen reader can use.
fn is_left_out(frame: &Frame, element: &Element) -> bool {
    match element.role {
        Role::Tooltip => true,
        Role::Text | Role::Header | Role::Image | Role::Status => {
            frame.name(element).trim().is_empty()
        }
        _ => false,
    }
}

fn node(
    frame: &Frame,
    element: &Element,
    view: &View<'_>,
    key: Key,
    parent: Option<usize>,
) -> Node {
    let (mut name, help) = words(frame, element);
    if name.is_empty() {
        let spare = spare_name(element.role).map(|text| text.get(view.lang));
        name.push_str(spare.unwrap_or_default());
    }
    Node {
        key,
        role: element.role,
        control: Control::of(element.role),
        kind: match element.role {
            // To UI Automation a switch is a button that can be toggled,
            // and that is what would be said.
            Role::Switch => Text::ReaderSwitchKind.get(view.lang),
            _ => "",
        },
        patterns: Patterns::NONE,
        name,
        help,
        held: held(element, view),
        enabled: !element.disabled,
        focusable: element.is_usable() && !element.aside,
        focused: false,
        selected: element.selected,
        place: element
            .position
            .map(|(index, count)| (index.saturating_add(1), count)),
        rect: PixelRect::on_screen(element.visible, view.origin, view.scale),
        offscreen: element.visible.is_empty(),
        live: false,
        parent,
        children: Vec::new(),
    }
}

/// The name and the help of an element: all the words it shows, and what
/// its tooltip adds to them. An element that shows no words is called by
/// its tooltip. The name is empty when there is no tooltip either.
pub(super) fn words(frame: &Frame, element: &Element) -> (String, String) {
    let shown = [frame.name(element).trim(), frame.also(element).trim()];
    let detail = frame.detail(element).trim();
    let name = shown.into_iter().filter(|words| !words.is_empty());
    let name = name.collect::<Vec<_>>().join(", ");
    if name.is_empty() {
        return (detail.to_owned(), String::new());
    }
    // The tooltip of an icon button is its name; said twice it is only
    // noise.
    let help = if shown.contains(&detail) { "" } else { detail };
    (name, help.to_owned())
}

fn held(element: &Element, view: &View<'_>) -> Held {
    match element.value {
        Value::None => Held::Nothing,
        Value::Toggle(on) => Held::Toggle(on),
        // How far a scroll area has scrolled is not something it holds.
        Value::Range { .. } if element.role == Role::ScrollArea => Held::Nothing,
        Value::Range {
            now,
            min,
            max,
            step,
        } => range(now, min, max, step),
        Value::Text { .. } => Held::Text((view.text)(element.id).unwrap_or_default()),
        Value::Secret { filled: true } => Held::Protected(Text::ReaderFilledIn.get(view.lang)),
        Value::Secret { filled: false } => Held::Protected(""),
    }
}

/// A range a client can rely on: ends in the right order and a value
/// between them. Anything else is passed on as holding nothing.
fn range(now: f32, min: f32, max: f32, step: f32) -> Held {
    if !(now.is_finite() && min.is_finite() && max.is_finite() && min <= max) {
        return Held::Nothing;
    }
    let step = if step.is_finite() && step > 0.0 {
        step
    } else {
        0.0
    };
    Held::Range {
        now: f64::from(now.clamp(min, max)),
        min: f64::from(min),
        max: f64::from(max),
        step: f64::from(step),
    }
}

#[cfg(test)]
mod tests;
