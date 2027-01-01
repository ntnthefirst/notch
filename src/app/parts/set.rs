//! All parts together.

use super::accessibility::Accessibility;
use super::ai::Ai;
use super::calendar::Calendar;
use super::calls::Calls;
use super::clipboard::Clipboard;
use super::focus::Focus;
use super::home::Home;
use super::mail::Mail;
use super::media::Media;
use super::notes::Notes;
use super::notifications::Notifications;
use super::settings::Settings;
use super::smart::Smart;
use super::tools::Tools;
use super::tray::Tray;
use super::updates::Updates;
use super::widgets::Widgets;
use super::{Lend, Lends, Name, Part, Start, With, neighbours};
use crate::calls::OpenWindow;
use crate::pages::Models;
use crate::pages::smart::has_room;
use crate::platform::window::WindowId;

pub struct Set {
    pub home: Home,
    pub media: Media,
    pub calendar: Calendar,
    pub tray: Tray,
    pub clipboard: Clipboard,
    pub notes: Notes,
    pub calls: Calls,
    pub notifications: Notifications,
    pub focus: Focus,
    pub ai: Ai,
    pub widgets: Widgets,
    pub settings: Settings,
    pub smart: Smart,
    pub accessibility: Accessibility,
    pub mail: Mail,
    pub updates: Updates,
}

impl Set {
    pub fn connect(tools: Tools, start: &mut Start<'_>) -> Self {
        // First: another part adds to its counters.
        let smart = Smart::connect(tools.smart, start);
        Self {
            home: Home::connect(tools.home),
            media: Media::connect(tools.media, start),
            calendar: Calendar::connect(tools.calendar, start),
            tray: Tray::connect(tools.tray, smart.counters(), start),
            clipboard: Clipboard::connect(tools.clipboard, start),
            notes: Notes::connect(start),
            calls: Calls::connect(tools.calls, start),
            notifications: Notifications::connect(tools.notifications, start),
            focus: Focus::connect(tools.focus, start),
            ai: Ai::connect(tools.ai, start),
            widgets: Widgets::connect(tools.widgets, start),
            settings: Settings::connect(tools.settings, start),
            smart,
            accessibility: Accessibility::connect(start),
            mail: Mail::connect(tools.mail, start),
            updates: Updates::connect(tools.updates, start),
        }
    }

    pub fn part(&mut self, name: Name) -> &mut dyn Part {
        match name {
            Name::Home => &mut self.home,
            Name::Media => &mut self.media,
            Name::Calendar => &mut self.calendar,
            Name::Tray => &mut self.tray,
            Name::Clipboard => &mut self.clipboard,
            Name::Notes => &mut self.notes,
            Name::Calls => &mut self.calls,
            Name::Notifications => &mut self.notifications,
            Name::Focus => &mut self.focus,
            Name::Ai => &mut self.ai,
            Name::Widgets => &mut self.widgets,
            Name::Settings => &mut self.settings,
            Name::Smart => &mut self.smart,
            Name::Accessibility => &mut self.accessibility,
            Name::Mail => &mut self.mail,
            Name::Updates => &mut self.updates,
        }
    }

    /// A worker of the part `name` has news.
    pub fn heard(&mut self, name: Name, with: &mut With<'_>) {
        self.part(name).heard(with);
        // It may be woken to say something, which goes out with the tree.
        if name == Name::Accessibility {
            self.accessibility.tell(self, with);
        }
    }

    /// A frame is on screen.
    pub fn drawn(&mut self, with: &mut With<'_>) {
        self.each(|part| part.drawn(with));
        self.accessibility.tell(self, with);
    }

    /// A screen reader asks what is on the panel of `window`.
    pub fn reader_object(
        &mut self,
        window: WindowId,
        wparam: usize,
        lparam: isize,
        with: &mut With<'_>,
    ) -> Option<isize> {
        self.accessibility.attach(window)?;
        self.accessibility.answer(wparam, lparam, self, with)
    }

    /// Calls every part, one after the other.
    pub fn each(&mut self, mut call: impl FnMut(&mut dyn Part)) {
        for name in Name::ALL {
            call(self.part(name));
        }
    }

    /// Lets every part follow what happened, and then those that need
    /// something of each other.
    pub fn follow(&mut self, with: &mut With<'_>) {
        self.each(|part| part.follow(with));
        neighbours::calls_and_focus(
            &mut self.calls,
            &mut self.notifications,
            &mut self.focus,
            with,
        );
        neighbours::video(&self.media, &mut self.focus, &mut self.smart, with);
        // Only the models together say what the small notch shows.
        let asks = self.smart.wants_room(with.now.ms);
        if asks {
            self.calls.read_microphone();
        }
        let room = asks && with.lend(self, |_, cx| has_room(cx));
        neighbours::appearances(
            &mut self.smart,
            &mut self.calendar,
            &self.ai,
            &mut self.focus,
            room,
            with,
        );
        neighbours::settings(
            &mut self.settings,
            &mut self.ai,
            &mut self.calendar,
            &mut self.smart,
            &mut self.mail,
            (&mut self.updates, &self.clipboard, &self.notifications),
            with,
        );
    }

    /// The earliest moment at which a part has something to do.
    pub fn due(&mut self) -> Option<u64> {
        Name::ALL
            .into_iter()
            .filter_map(|name| self.part(name).due())
            .min()
    }

    /// Calls the parts whose moment has come.
    pub fn tick(&mut self, with: &mut With<'_>) {
        self.each(|part| {
            if part.due().is_some_and(|due| due <= with.now.ms) {
                part.tick(with);
            }
        });
    }

    /// What all parts lend for one frame.
    pub fn lend(&self) -> Lent<'_> {
        Lent {
            media: self.media.lend(),
            calendar: self.calendar.lend(),
            tray: self.tray.lend(),
            clipboard: self.clipboard.lend(),
            notes: self.notes.lend(),
            calls: self.calls.lend(),
            notifications: self.notifications.lend(),
            focus: self.focus.lend(),
            ai: self.ai.lend(),
            widgets: self.widgets.lend(),
            smart: self.smart.lend(),
            windows: self.home.windows(),
            mail: self.mail.lend(),
            updates: self.updates.lend(),
        }
    }
}

/// What the parts lend for one frame, for the models to borrow from.
pub struct Lent<'a> {
    media: <Media as Lends>::Lent<'a>,
    calendar: <Calendar as Lends>::Lent<'a>,
    tray: <Tray as Lends>::Lent<'a>,
    clipboard: <Clipboard as Lends>::Lent<'a>,
    notes: <Notes as Lends>::Lent<'a>,
    calls: <Calls as Lends>::Lent<'a>,
    notifications: <Notifications as Lends>::Lent<'a>,
    focus: <Focus as Lends>::Lent<'a>,
    ai: <Ai as Lends>::Lent<'a>,
    widgets: <Widgets as Lends>::Lent<'a>,
    smart: <Smart as Lends>::Lent<'a>,
    windows: &'a [OpenWindow],
    mail: <Mail as Lends>::Lent<'a>,
    updates: <Updates as Lends>::Lent<'a>,
}

impl Lent<'_> {
    pub fn models(&self) -> Models<'_> {
        let mut models = Models::default();
        self.media.fill(&mut models);
        self.calendar.fill(&mut models);
        self.tray.fill(&mut models);
        self.clipboard.fill(&mut models);
        self.notes.fill(&mut models);
        self.calls.fill(&mut models);
        self.notifications.fill(&mut models);
        self.focus.fill(&mut models);
        self.ai.fill(&mut models);
        self.widgets.fill(&mut models);
        self.smart.fill(&mut models);
        models.windows = self.windows;
        self.mail.fill(&mut models);
        self.updates.fill(&mut models);
        models
    }
}
