//! Newer versions of Notch. The app behind it is [`UpdatesApp`].
//!
//! The one timer of the parts wakes it for a look, once a day at most.
//! Installing starts with a press in the settings and nowhere else; no
//! effect of a page and no request of a tool leads here.

use std::path::PathBuf;
use std::sync::Arc;
use std::thread;

use super::{Ask, Changed, Lend, Lends, Moment, Name, Part, Start, With};
use crate::app::updates::{Stage, UpdateAct, UpdateView, UpdatesApp};
use crate::calendar::clock::Clock;
use crate::calendar::date::Timestamp;
use crate::calendar::zone::Zones;
use crate::net::Fetcher;
use crate::pages::Models;
use crate::theme::updates::SETTLED_MS;
use crate::updates::place;
use crate::updates::relay::After;

/// The name of the thread that removes an old version, for a debugger.
const THREAD: &str = "notch-tidy";

pub struct Tools {
    pub network: Arc<dyn Fetcher + Send + Sync>,
    /// The program that an update replaces.
    pub program: Option<PathBuf>,
}

pub struct Updates {
    app: UpdatesApp,
    zones: Arc<dyn Zones + Send + Sync>,
    /// When the next look by itself is, on the clock of the app.
    next: Option<u64>,
    /// This version took over, and says so at this moment.
    arrived: Option<(u64, After)>,
    /// What an earlier update left behind was looked for.
    tidied: bool,
    /// What the icon in the notification area was last told.
    told: bool,
}

impl Updates {
    pub fn connect(tools: Tools, start: &mut Start<'_>) -> Self {
        let wake = start.wake(Name::Updates);
        let now = start.now.wall.unix_ms;
        let data = start.data.clone();
        let app = UpdatesApp::start(data, tools.network, tools.program, wake, now);
        let mut part = Self {
            app,
            zones: Arc::clone(&start.zones),
            next: None,
            arrived: None,
            tidied: false,
            told: false,
        };
        part.reckon(start.settings.updates.automatic, &start.now);
        part
    }

    /// This is the new version, and the old one waits to hear that it runs.
    pub fn arrived(&mut self, after: After, with: &With<'_>) {
        self.arrived = Some((with.now.ms.saturating_add(SETTLED_MS), after));
    }

    /// Does what the user asked for in the settings.
    pub fn act(&mut self, act: UpdateAct, with: &mut With<'_>) {
        self.app.act(act, with.now.wall.unix_ms);
        self.reckon(with.settings.updates.automatic, &with.now);
    }

    /// How it all stands, for the window with the settings.
    pub fn view(&self, with: &With<'_>) -> UpdateView {
        let clock = Clock::new(&*self.zones, &with.look.zone);
        let local = |at: Timestamp| clock.local(at);
        self.app.view(with.now.wall.local, local)
    }

    /// Works out when the next look is. Only when something changed that
    /// it depends on, so that the timer is not set again all the time.
    fn reckon(&mut self, automatic: bool, now: &Moment) {
        let wall = now.wall.unix_ms;
        let next = self.app.next_look(wall).filter(|_| automatic);
        self.next = next.map(|at| now.ms.saturating_add(at.saturating_sub(wall)));
    }

    /// Removes what earlier updates left beside the program, once and out
    /// of the way of everything. Never while a new version stands there
    /// that did not take over yet.
    fn tidy(&mut self) {
        let Some(program) = self.app.program().cloned() else {
            return;
        };
        self.tidied = true;
        let after = self.arrived.take().map(|(_, after)| after);
        let work = move || match after {
            Some(after) => after.see_off(&program),
            None => place::tidy(&program),
        };
        // Without a thread it waits for the next time the app runs.
        let _ = thread::Builder::new().name(THREAD.to_owned()).spawn(work);
    }
}

impl Part for Updates {
    fn heard(&mut self, with: &mut With<'_>) {
        let (fresh, placed) = self.app.take_in(with.now.wall.unix_ms);
        if let Some(placed) = placed {
            with.ask(Ask::Restart(placed));
        }
        if fresh {
            self.reckon(with.settings.updates.automatic, &with.now);
        }
    }

    /// The gear and the icon in the notification area say that there is a
    /// newer version.
    fn follow(&mut self, with: &mut With<'_>) {
        let newer = self.app.has_newer();
        if self.told != newer {
            self.told = newer;
            with.ask(Ask::Newer(newer));
            with.redraw();
        }
    }

    fn due(&self) -> Option<u64> {
        let arrived = self.arrived.as_ref().map(|(at, _)| *at);
        [arrived, self.next].into_iter().flatten().min()
    }

    fn tick(&mut self, with: &mut With<'_>) {
        let now = with.now.ms;
        if let Some((_, after)) = self.arrived.as_ref().filter(|(at, _)| *at <= now) {
            after.report();
            self.tidy();
        }
        if self.next.is_some_and(|at| at <= now) {
            self.app.look(with.now.wall.unix_ms);
            self.reckon(with.settings.updates.automatic, &with.now);
        }
    }

    /// The panel was open, so this version works: what an update that was
    /// broken off left behind can go.
    fn closing(&mut self, _with: &mut With<'_>) {
        if !self.tidied && self.arrived.is_none() && self.app.stage() == Stage::Idle {
            self.tidy();
        }
    }

    fn changed(&mut self, what: Changed, with: &mut With<'_>) {
        if matches!(what, Changed::Settings | Changed::Windows | Changed::Awake) {
            self.reckon(with.settings.updates.automatic, &with.now);
        }
    }
}

/// Whether the gear says that there is a newer version.
pub struct Mark(bool);

impl Lend for Mark {
    fn fill<'a>(&'a self, models: &mut Models<'a>) {
        models.newer_version = self.0;
    }
}

impl Lends for Updates {
    type Lent<'a> = Mark;

    fn lend(&self) -> Mark {
        Mark(self.app.has_newer())
    }
}
