//! What goes into the reveal machine and what comes out of it.

/// A point in time on the host's monotonic clock, in milliseconds. Only
/// differences matter, so any starting point works.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Moment(pub u64);

impl Moment {
    /// The moment `ms` milliseconds later.
    pub const fn after(self, ms: u32) -> Self {
        Self(self.0.saturating_add(ms as u64))
    }

    /// Milliseconds from `earlier` to this moment; zero if it is not earlier.
    pub const fn since(self, earlier: Self) -> u64 {
        self.0.saturating_sub(earlier.0)
    }
}

/// Where the pointer is. The areas are nested. The host reports the innermost
/// one that contains the pointer, whatever the panel shows at that moment;
/// the machine decides what it means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    /// On the strip of the top screen edge that triggers a reveal.
    Edge,
    /// Within the outline of the small notch, below that strip.
    Notch,
    /// Within the outline of the open panel, outside the small notch.
    Panel,
    /// Anywhere else.
    Away,
}

/// The user's choice of how the panel behaves when left alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Hidden until the top edge is pushed.
    AutoHide,
    /// The small notch always shows.
    AlwaysVisible,
}

/// What the panel shows. Ordered from least to most.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Target {
    Hidden,
    Small,
    Open,
}

/// The state of the machine: what shows, and why nothing shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Nothing shows; pushing the edge reveals the notch.
    Hidden,
    Small,
    Open,
    /// Put away by the user. Nothing shows and the edge is ignored until
    /// [`Event::Toggle`] brings the notch back.
    Tucked,
    /// A full-screen app is in front. Nothing shows and nothing reacts; the
    /// earlier state returns when it ends.
    Suppressed,
}

/// The timers the machine asks the host to run. Each is one-shot, and at most
/// one is pending at any time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Timer {
    /// The pointer rests on the edge: reveal when it fires.
    Dwell,
    /// The pointer rests on the small notch: open when it fires.
    Rest,
    /// The pointer left the open panel: close to small when it fires.
    Close,
    /// The pointer left the small notch: hide when it fires.
    Hide,
}

/// Something that happened. `P` is the host's own type for a page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event<P> {
    /// The pointer is now in this zone.
    Cursor(Zone),
    /// A raw mouse report arrived. `up` is how far the mouse moved towards
    /// the top of the screen, in device units: the negated `lLastY` of the
    /// report. Negative values are movement away from the edge.
    RawMotion { up: i32 },
    /// A complete primary click, press and release without a drag, with the
    /// pointer in this zone.
    Click(Zone),
    /// A file is being dragged and hovers in this zone.
    FileDrag(Zone),
    /// The file drag is over: dropped, cancelled, or it left the panel. The
    /// pointer is now in this zone.
    FileDragEnded(Zone),
    /// The pointer is held down on the notch or panel and has moved `up`
    /// DIPs towards the top of the screen since it was pressed.
    PressDrag { up: f32 },
    /// The hotkey that hides the panel and brings it back.
    Toggle,
    /// A request to open the panel on this page, from a hotkey for example.
    OpenPage(P),
    /// A request to open the panel on whatever page it shows, as from a key
    /// on the small notch.
    Open,
    /// The user is done with the panel, as with Escape. What shows on its
    /// own stays; the pointer opens it again once it has been elsewhere.
    Close,
    /// Something wants to be seen on the small notch (`true`), or has been
    /// (`false`). Meanwhile the notch shows, unless it was put away, and
    /// the pointer can rest on it without opening it.
    Notice(bool),
    /// A full-screen app came to the front (`true`) or went away (`false`).
    FullScreen(bool),
    /// The user chose another mode.
    Mode(Mode),
    /// The panel took keyboard focus (`true`) or gave it back (`false`).
    /// While it has focus it does not close by itself.
    Focus(bool),
    /// A timer the machine asked for has run out.
    TimerFired(Timer),
}

/// Something the host has to do. `P` is the host's own type for a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect<P> {
    /// Bring this page to the front. The panel is open, or opens through a
    /// [`Effect::Show`] that follows in the same batch.
    ShowPage(P),
    /// What the panel shows has changed.
    Show(Target),
    /// Stop this timer; it must not fire any more.
    CancelTimer(Timer),
    /// Fire [`Event::TimerFired`] once, after this many milliseconds. A
    /// pending timer of the same name is replaced.
    StartTimer(Timer, u32),
    /// Start (`true`) or stop (`false`) listening to raw mouse input.
    ListenRaw(bool),
}
