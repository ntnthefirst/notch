//! Screen brightness, as the system page shows and sets it.
//!
//! A PC can dim two kinds of screen. The built-in panel of a laptop takes
//! one of the levels its driver lists. An external monitor takes a value in
//! a range of its own, sent over its cable, if it listens to that at all.
//! A screen that does neither is a normal answer: it gets one sentence
//! where the others get a slider.
//!
//! This file holds the arithmetic and the bookkeeping. Asking the screens
//! is done by [`crate::platform::brightness`].

use crate::strings::Text;

/// A brightness as the slider shows it, from 0 to 100.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Percent(u8);

impl Percent {
    pub const MIN: Self = Self(0);
    pub const MAX: Self = Self(100);

    /// A value above 100 becomes 100.
    pub fn new(value: u32) -> Self {
        Self(value.min(100) as u8)
    }

    pub const fn get(self) -> u8 {
        self.0
    }
}

/// Why a screen has no slider, or why moving it did nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The screen does not let a PC set its brightness.
    NotSupported,
    /// The screen takes a brightness, but did not take this one.
    Failed,
}

impl Refusal {
    /// The one sentence that explains it.
    pub const fn text(self) -> Text {
        match self {
            Self::NotSupported => Text::BrightnessNotSupported,
            Self::Failed => Text::BrightnessFailed,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    BuiltIn,
    External,
}

/// What a screen is called on the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Title<'a> {
    /// The name the monitor gives itself.
    Name(&'a str),
    /// Words of our own, for a screen without a usable name.
    Text(Text),
}

/// One screen with what is known about its brightness.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Screen {
    pub kind: Kind,
    /// The name the monitor reports, or empty.
    pub name: String,
    /// Where the slider stands, or why there is none.
    pub brightness: Result<Percent, Refusal>,
}

impl Screen {
    pub fn title(&self) -> Title<'_> {
        let name = self.name.trim();
        match self.kind {
            // A built-in panel reports a part number at best.
            Kind::BuiltIn => Title::Text(Text::ScreenBuiltIn),
            Kind::External if name.is_empty() => Title::Text(Text::ScreenExternal),
            Kind::External => Title::Name(name),
        }
    }
}

/// Which screen a line of the page stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    BuiltIn,
    /// A plugged-in monitor, by its place among those.
    External(usize),
}

/// Finds the screen behind line `index` of a page that lists the built-in
/// screen first, if there is one, and then `externals` plugged-in ones.
pub fn slot(has_built_in: bool, externals: usize, index: usize) -> Option<Slot> {
    let first_external = usize::from(has_built_in);
    if index < first_external {
        return Some(Slot::BuiltIn);
    }
    let at = index - first_external;
    (at < externals).then_some(Slot::External(at))
}

/// The values an external monitor takes for its brightness.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Range {
    min: u32,
    max: u32,
}

impl Range {
    /// `None` for a range without room, which a monitor reports when it
    /// does not really support brightness.
    pub fn new(min: u32, max: u32) -> Option<Self> {
        (min < max).then_some(Self { min, max })
    }

    fn span(self) -> u64 {
        u64::from(self.max - self.min)
    }

    /// Where a value of the monitor stands on the slider. A value outside
    /// the range counts as its nearest end.
    pub fn percent(self, raw: u32) -> Percent {
        let above = u64::from(raw.clamp(self.min, self.max) - self.min);
        let span = self.span();
        Percent::new(((above * 100 + span / 2) / span) as u32)
    }

    /// The monitor's value for a place on the slider.
    pub fn raw(self, percent: Percent) -> u32 {
        let above = (u64::from(percent.get()) * self.span() + 50) / 100;
        self.min + above as u32
    }
}

/// The brightness levels a built-in panel supports, lowest first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Levels(Vec<u8>);

impl Levels {
    /// Takes the list as the driver gives it, in any order and with
    /// repeats. `None` when no usable level is in it.
    pub fn new(reported: &[u8]) -> Option<Self> {
        let mut levels: Vec<u8> = reported.iter().copied().filter(|l| *l <= 100).collect();
        levels.sort_unstable();
        levels.dedup();
        (!levels.is_empty()).then_some(Self(levels))
    }

    /// The supported level closest to what was asked. Halfway between two
    /// levels the brighter one wins.
    pub fn nearest(&self, wanted: Percent) -> Percent {
        let wanted = wanted.get();
        let closest = self
            .0
            .iter()
            .copied()
            .min_by_key(|level| (level.abs_diff(wanted), u8::MAX - level))
            .unwrap_or(wanted);
        Percent(closest)
    }
}

/// Which of the two values a built-in panel keeps is the one on screen.
/// The panel names the power source it follows; a panel that names
/// neither is judged by the plug.
pub fn panel_level(policy: PanelPolicy, on_mains: u8, on_battery: u8, plugged_in: bool) -> u8 {
    match policy {
        PanelPolicy::Mains => on_mains,
        PanelPolicy::Battery => on_battery,
        PanelPolicy::Unclear if plugged_in => on_mains,
        PanelPolicy::Unclear => on_battery,
    }
}

/// The power source a built-in panel says its brightness follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelPolicy {
    Mains,
    Battery,
    /// Both at once, or a value that means nothing.
    Unclear,
}

/// One way a picture leaves the PC, as the display configuration has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    /// The Windows name of the desktop area it shows, such as
    /// `\\.\DISPLAY1`. Two outputs share one when they show the same.
    pub source: String,
    /// The name the monitor reports, or empty.
    pub name: String,
    /// It is the panel that is part of the PC.
    pub built_in: bool,
}

/// One monitor as found when asking each for its brightness.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// The desktop area it shows; matches [`Output::source`].
    pub source: String,
    /// It answered the question.
    pub answers: bool,
}

/// What a found monitor turns out to be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Role {
    /// The panel of the PC itself, which has its own way of dimming and
    /// its own line on the page.
    BuiltIn,
    /// A monitor that was plugged in, with the name it reports.
    External(String),
}

/// Tells built-in panels from plugged-in monitors, and names the latter.
///
/// The two lists come from different corners of Windows and only share
/// the desktop area. Within one area a built-in panel never answers, so
/// the silent monitors are matched to the built-in outputs first. The
/// rest get the names of the other outputs in order. One role per found
/// monitor, in the same order.
pub fn roles(outputs: &[Output], found: &[Found]) -> Vec<Role> {
    let mut free: Vec<&Output> = outputs.iter().collect();
    let mut take = |source: &str, built_in: bool| {
        let at = free
            .iter()
            .position(|output| output.built_in == built_in && output.source == source)?;
        Some(free.remove(at))
    };
    let built_in: Vec<bool> = found
        .iter()
        .map(|monitor| !monitor.answers && take(&monitor.source, true).is_some())
        .collect();
    found
        .iter()
        .zip(built_in)
        .map(|(monitor, built_in)| {
            if built_in {
                return Role::BuiltIn;
            }
            let name = take(&monitor.source, false).map(|output| output.name.trim());
            Role::External(name.unwrap_or_default().to_owned())
        })
        .collect()
}

#[cfg(test)]
mod tests;
