//! The calendars, for every page that shows them, and the reminders that
//! come out of them on the small notch. See [`Calendars`].
//!
//! A reminder is something nobody asked for at that moment, so it follows
//! the rule of `src/smart` for those: one at a time, none during focus,
//! full screen or screen sharing, and it leaves by itself. What does not
//! show for one of those reasons stays due and shows when it may.

use std::sync::Arc;

use super::{Ask, Changed, Lend, Lends, Name, Part, Start, With};
use crate::app::calendar::{Asked, Calendars, DueReminder, Lent, Parts};
use crate::net::Fetcher;
use crate::pages::calendar::{CalendarEffect, Reminder};
use crate::pages::{Models, Want};
use crate::panel::View;
use crate::settings::Settings;
use crate::settings::pages::Page;
use crate::theme::small::REMINDER_MS;

pub struct Tools {
    pub network: Arc<dyn Fetcher + Send + Sync>,
}

/// Whether the user wants reminders at all: not with the switch off, nor
/// with the calendar page off.
fn reminds(settings: &Settings) -> bool {
    settings.calendar.reminders && settings.pages.is_enabled(Page::Calendar)
}

/// The reminder that shows.
struct Showing {
    about: DueReminder,
    /// When it has been there long enough. That only counts while the
    /// small notch is on screen: with the panel open nobody sees it.
    until: Option<u64>,
}

pub struct Calendar {
    /// `None` when Windows would not give them a thread.
    app: Option<Calendars>,
    due: Option<u64>,
    wanted: bool,
    /// Whether anything that nobody asked for may show.
    allowed: bool,
    /// Something else shows that nobody asked for. A reminder that comes
    /// due meanwhile waits for it to leave.
    waits: bool,
    reminder: Option<Showing>,
}

impl Calendar {
    pub fn connect(tools: Tools, start: &mut Start<'_>) -> Self {
        let parts = Parts {
            dir: start.data.clone(),
            network: tools.network,
            zones: Arc::clone(&start.zones),
            zone: start.look.zone.clone(),
            order: start.look.order,
            lang: start.look.lang,
            notify: start.wake(Name::Calendar),
        };
        Self {
            app: Calendars::start(parts, start.now.wall).ok(),
            due: None,
            wanted: false,
            allowed: reminds(start.settings),
            waits: false,
            reminder: None,
        }
    }

    /// The subscribed calendars, for the window with the settings.
    pub fn book(&mut self) -> Option<&mut Calendars> {
        self.app.as_mut()
    }

    pub fn carry_out(&mut self, effect: CalendarEffect, with: &mut With<'_>) {
        let Some(app) = &mut self.app else {
            return;
        };
        if app.take(effect, with.now.wall) == Asked::Settings {
            with.ask(Ask::ShowSettings);
        }
        with.redraw();
        self.work(with);
    }

    /// Picks up what is ready, starts what is due and finds out when to
    /// come back.
    fn work(&mut self, with: &mut With<'_>) {
        let Some(app) = &mut self.app else {
            return;
        };
        let ticked = app.tick(with.now.wall, self.wanted, with.saving);
        with.redraw_if(ticked.changed);
        // Without a single event nothing can come due, and the day that
        // begins at midnight only matters to a page that shows it.
        let matters = self.wanted || !app.is_empty();
        self.due = ticked.wake.filter(|_| matters).map(|at| with.now.when(at));
        self.remind(with);
    }

    /// Shows the reminder that has waited longest, when it may, and takes
    /// away one that is no longer due.
    fn remind(&mut self, with: &mut With<'_>) {
        let Some(app) = &self.app else {
            return;
        };
        let due = app.due(with.now.wall.instant());
        let holds = |showing: &Showing| due.iter().any(|due| due.id == showing.about.id);
        if self.reminder.is_some() && !(self.allowed && self.reminder.as_ref().is_some_and(holds)) {
            self.reminder = None;
            with.ask(Ask::Notice(false));
            with.redraw();
        }
        if self.allowed && !self.waits && self.reminder.is_none() {
            self.reminder = due.into_iter().next().map(|about| {
                with.ask(Ask::Notice(true));
                with.redraw();
                Showing { about, until: None }
            });
        }
    }

    /// Whether a reminder stands on the small notch.
    pub const fn is_reminding(&self) -> bool {
        self.reminder.is_some()
    }

    /// Holds reminders back while something else shows by itself.
    pub fn make_way(&mut self, waits: bool, with: &mut With<'_>) {
        if waits != self.waits {
            self.waits = waits;
            self.remind(with);
        }
    }

    /// Counts how long the reminder is there to be seen.
    fn count(&mut self, seen: bool, with: &mut With<'_>) {
        let begins = |showing: &Showing| seen && showing.until.is_none();
        if self.reminder.as_ref().is_some_and(begins) {
            // It may have waited for this long enough to be of no use.
            self.remind(with);
        }
        if let Some(showing) = &mut self.reminder {
            let until = with.now.ms.saturating_add(REMINDER_MS);
            showing.until = seen.then(|| showing.until.unwrap_or(until));
        }
    }
}

impl Part for Calendar {
    fn heard(&mut self, with: &mut With<'_>) {
        self.work(with);
    }

    fn follow(&mut self, with: &mut With<'_>) {
        let wanted = with.wants.has(Want::Agenda);
        let allowed = reminds(with.settings) && with.situation.refusal().is_none();
        let comes_or_goes = wanted != self.wanted;
        let turned = allowed != self.allowed;
        self.wanted = wanted;
        self.allowed = allowed;
        if comes_or_goes {
            self.work(with);
        } else if turned {
            self.remind(with);
        }
    }

    fn due(&self) -> Option<u64> {
        let until = self.reminder.as_ref().and_then(|showing| showing.until);
        [self.due, until].into_iter().flatten().min()
    }

    fn tick(&mut self, with: &mut With<'_>) {
        let over = |showing: &Showing| showing.until.is_some_and(|until| until <= with.now.ms);
        if let Some(showing) = self.reminder.as_ref().filter(|showing| over(showing)) {
            // Seen or not, it had its time.
            let id = showing.about.id.clone();
            if let Some(app) = &mut self.app {
                app.shown(id);
            }
        }
        self.work(with);
    }

    fn drawn(&mut self, with: &mut With<'_>) {
        let on_small = |view| matches!(view, View::Small(body) if body.top() >= 0.0);
        let seen = with.scene.is_some_and(|scene| on_small(scene.view));
        self.count(seen, with);
    }

    fn hidden(&mut self, with: &mut With<'_>) {
        self.count(false, with);
    }

    fn changed(&mut self, what: Changed, with: &mut With<'_>) {
        match what {
            Changed::Windows => {
                if let Some(app) = &mut self.app {
                    app.set_lang(with.look.lang);
                    app.move_to(with.look.zone.clone(), with.look.order);
                }
                self.work(with);
            }
            Changed::Awake | Changed::Saving => self.work(with),
            Changed::Settings | Changed::Answered => {}
        }
    }

    fn close(&mut self) {
        if let Some(app) = self.app.take() {
            app.finish();
        }
    }
}

/// The agendas of one frame, and the reminder.
pub struct Agendas<'a> {
    lent: Option<Lent<'a>>,
    reminder: Option<&'a Showing>,
}

impl Lend for Agendas<'_> {
    fn fill<'a>(&'a self, models: &mut Models<'a>) {
        if let Some(lent) = &self.lent {
            models.planner = lent.planner();
            models.calendar = lent.state();
        }
        models.reminder = self.reminder.map(|showing| Reminder {
            id: &showing.about.id,
            title: &showing.about.title,
            start: showing.about.start,
            all_day: showing.about.all_day,
        });
    }
}

impl Lends for Calendar {
    type Lent<'a> = Agendas<'a>;

    fn lend(&self) -> Agendas<'_> {
        Agendas {
            lent: self.app.as_ref().map(Calendars::lend),
            reminder: self.reminder.as_ref(),
        }
    }
}
