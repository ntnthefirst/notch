//! What the notch does by itself: it learns which page is used while which
//! app is in front, says that a question waits or that a download is done,
//! and offers what fits the app in front. The rules are in `src/smart`,
//! what follows from them in [`crate::app::smart`].
//!
//! Only names are kept, in two files of the data folder: the habits, and
//! the offers that were waved away. The settings show and clear them. The
//! app in front is asked when the panel comes and when it opens, and the
//! files are written when the panel has left and when the app ends. The
//! one thing that runs is a thread that sleeps until Windows reports
//! something in the folder with the downloads, unless the user does not
//! want that.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use super::{Ask, Lend, Lends, Name, Part, Start, Wake, With, offer};
use crate::app::smart::{About, Appearing, Arrived, Facts, Looked};
use crate::media::SessionId;
use crate::pages::{Effect, Models, Notice, PageId, SmartEffect, TrayEffect};
use crate::panel::View;
use crate::settings::pages::Page;
use crate::shelf::targets::Action;
use crate::smart::counters::{AppUsage, Counters, Usage};
use crate::smart::downloads::{Downloads, Watch};
use crate::smart::front::Front;
use crate::smart::restraint::{Dismissals, DownloadAction};
use crate::storage::DataDir;

/// Where the counters are kept.
const HABITS: &str = "habits.txt";
/// Where it is kept what was waved away.
const DISMISSALS: &str = "dismissals.txt";

pub struct Tools {
    pub front: Arc<dyn Front>,
    pub downloads: Arc<dyn Downloads>,
}

pub struct Smart {
    tools: Tools,
    wake: Wake,
    data: DataDir,
    counters: Rc<RefCell<Counters>>,
    /// What the two files hold.
    saved: (Counters, Dismissals),
    /// The app that was in front when the panel opened, until the page
    /// that was used has been counted.
    from: Option<String>,
    appearing: Appearing,
    /// The small notch is held out.
    out: bool,
    /// The folder is followed, or that was tried.
    follows: bool,
    watch: Option<Watch>,
    front: Looked,
    /// The panel is on screen.
    here: bool,
    /// It has opened, and is not small again yet.
    open: bool,
    /// The page that was there when it began to close. The next one to
    /// open on is chosen before the panel is small.
    left_on: Option<PageId>,
}

impl Smart {
    pub fn connect(tools: Tools, start: &mut Start<'_>) -> Self {
        // A damaged file is set aside by the load, and counting begins
        // anew.
        let counters: Counters = start
            .data
            .load(HABITS, |bytes| {
                Counters::import(std::str::from_utf8(bytes).ok()?).ok()
            })
            .value;
        let dismissals: Dismissals = start
            .data
            .load(DISMISSALS, |bytes| {
                Dismissals::import(std::str::from_utf8(bytes).ok()?).ok()
            })
            .value;
        Self {
            tools,
            wake: start.wake(Name::Smart),
            data: start.data.clone(),
            saved: (counters.clone(), dismissals.clone()),
            counters: Rc::new(RefCell::new(counters)),
            from: None,
            appearing: Appearing::new(dismissals),
            out: false,
            follows: false,
            watch: None,
            front: Looked::default(),
            here: false,
            open: false,
            left_on: None,
        }
    }

    /// The counters, for a part that adds to them. What it adds is kept
    /// with the rest.
    pub fn counters(&self) -> Rc<RefCell<Counters>> {
        Rc::clone(&self.counters)
    }

    /// What was learned, for the settings to show.
    pub fn summary(&self, now_ms: u64) -> Vec<AppUsage> {
        let mut counters = self.counters.borrow_mut();
        counters.decay(now_ms);
        counters.summary()
    }

    /// Whether the user waved anything away that is remembered.
    pub fn has_dismissals(&self) -> bool {
        !self.appearing.dismissals().is_empty()
    }

    /// Forgets everything, on the disk too.
    pub fn reset(&mut self) {
        self.counters.borrow_mut().reset();
        self.appearing.reset();
        self.save();
    }

    /// Counts the page the user leaves the panel on.
    fn count(&mut self, with: &With<'_>) {
        let page = self.left_on.take().or_else(|| with.host.current());
        let (Some(app), Some(page)) = (self.from.take(), page) else {
            return;
        };
        let mut counters = self.counters.borrow_mut();
        counters.record(Usage::Page, &app, page.code(), with.now.wall.unix_ms);
    }

    fn save(&mut self) {
        // What cannot be written is tried again later, and is no loss
        // worth a sentence.
        let counters = self.counters.borrow();
        if *counters != self.saved.0 {
            let written = self.data.write(HABITS, counters.export().as_bytes());
            if written.is_ok() {
                self.saved.0 = counters.clone();
            }
        }
        let dismissals = self.appearing.dismissals();
        if *dismissals != self.saved.1 {
            let written = self.data.write(DISMISSALS, dismissals.export().as_bytes());
            if written.is_ok() {
                self.saved.1 = dismissals.clone();
            }
        }
    }

    /// The nudge of a focus session, for the small notch.
    pub fn nudge(&mut self, app: String) {
        self.appearing.nudge(app);
    }

    /// Whether something stands on the small notch that nobody asked for.
    pub const fn is_out(&self) -> bool {
        self.appearing.came_by_itself()
    }

    /// Takes away what has to go.
    pub fn leave(&mut self, facts: &Facts<'_>, with: &mut With<'_>) {
        let left = self.appearing.leave(facts);
        with.redraw_if(left);
        self.hold(with);
    }

    /// Shows what waits, when it may. `room` is whether nothing on the
    /// small notch matters more than what fits the app in front.
    pub fn come(&mut self, facts: &Facts<'_>, room: bool, with: &mut With<'_>) {
        let mut came = self.appearing.come(facts);
        if let Some((first, process)) = self.front.take_first(facts.now_ms).filter(|_| room) {
            came |= self.appearing.offer(first, process, facts);
        }
        with.redraw_if(came);
        self.hold(with);
    }

    /// Holds the small notch out for as long as something shows by itself.
    fn hold(&mut self, with: &mut With<'_>) {
        let out = self.is_out();
        if out != self.out {
            self.out = out;
            with.ask(Ask::Notice(out));
        }
    }

    /// Whether the user has just brought the small notch up, and there is
    /// something to offer.
    pub fn wants_room(&self, now_ms: u64) -> bool {
        self.front.wants_room(now_ms)
    }

    /// The app in front, when it was looked at.
    pub fn process(&self) -> Option<&str> {
        self.front.process()
    }

    /// The session that plays a video in the app in front, as it is now.
    pub fn set_video(&mut self, video: Option<SessionId>, with: &mut With<'_>) {
        self.front.set_video(video);
        self.weigh(with);
    }

    /// Works out what fits the app in front.
    fn weigh(&mut self, with: &mut With<'_>) {
        let silenced = |offer, process: &str| self.appearing.is_silenced(offer, process);
        let changed = self.front.weigh(&with.settings.pages, silenced);
        with.redraw_if(changed);
    }

    /// Looks which app is in front, now that the panel comes or opens.
    fn look(&mut self, came_ms: Option<u64>) {
        self.front.look(&self.tools.front, came_ms, &self.wake);
    }

    fn follow_downloads(&mut self, with: &With<'_>) {
        let wanted = with.settings.general.offer_downloads;
        if wanted == self.follows {
            return;
        }
        self.follows = wanted;
        // Letting go of it ends its thread.
        self.watch = None;
        if wanted {
            let wake = Arc::clone(&self.wake);
            let folder = self.tools.downloads.folder();
            self.watch = folder.and_then(|folder| Watch::start(folder, move || wake()));
        } else {
            self.appearing.forget_downloads(with.now.ms);
        }
    }

    /// Does what the user answered. `muted` is whether the microphone is
    /// muted now.
    pub fn carry_out(&mut self, effect: SmartEffect, muted: bool, with: &mut With<'_>) {
        match effect {
            SmartEffect::Dismiss => self.appearing.dismiss(with.now.ms),
            SmartEffect::Taken => {
                self.appearing.taken(with.now.ms);
            }
            SmartEffect::Download(action) => {
                if let Some(About::Download(file)) = self.appearing.taken(with.now.ms) {
                    with.ask(Ask::Do(match action {
                        DownloadAction::Open => Effect::Tray(TrayEffect::Open(file.path)),
                        DownloadAction::Keep => Effect::Take(Action::Keep(vec![file.path])),
                        DownloadAction::Convert => Effect::Take(Action::Convert(vec![file.path])),
                    }));
                }
            }
            SmartEffect::Offer(chosen) => {
                if self.appearing.showing() == Some(&About::Offers) {
                    self.appearing.taken(with.now.ms);
                }
                if let Some(app) = self.front.app().cloned() {
                    offer::carry_out(chosen, app, muted, with);
                }
            }
        }
        self.hold(with);
        with.redraw();
    }
}

impl Part for Smart {
    fn heard(&mut self, with: &mut With<'_>) {
        if let Some(path) = self.watch.as_ref().and_then(Watch::take) {
            let keeps = with.settings.pages.is_enabled(Page::Tray);
            self.appearing
                .downloaded(Arrived::new(path, keeps, with.now.ms));
        }
        if self.front.take_selected() {
            self.weigh(with);
        }
    }

    fn follow(&mut self, with: &mut With<'_>) {
        self.follow_downloads(with);
    }

    fn due(&self) -> Option<u64> {
        self.appearing.due()
    }

    fn opening(&mut self, _: &mut With<'_>) {
        self.open = true;
        self.look(None);
        self.from = self.process().map(str::to_owned);
    }

    fn closing(&mut self, with: &mut With<'_>) {
        self.left_on = with.host.current();
    }

    fn drawn(&mut self, with: &mut With<'_>) {
        let comes = !std::mem::replace(&mut self.here, true);
        let view = with.scene.map(|scene| scene.view);
        let small = matches!(view, Some(View::Small(_)));
        if matches!(view, Some(View::Open(_))) {
            self.left_on = None;
        }
        // `closing` would be too early: a panel that springs into place
        // calls it as well.
        if small && std::mem::take(&mut self.open) {
            self.count(with);
            self.front.forget();
        }
        // A notch that came by itself was not brought up by the user.
        if comes && small && !self.out {
            self.look(Some(with.now.ms));
        }
    }

    fn hidden(&mut self, with: &mut With<'_>) {
        self.count(with);
        self.appearing.hidden(with.now.ms);
        self.front.forget();
        self.here = false;
        self.open = false;
        self.save();
    }

    fn close(&mut self) {
        self.watch = None;
        self.save();
    }
}

/// What shows and what fits, for one frame.
pub struct Shown<'a> {
    about: Option<&'a About>,
    front: &'a Looked,
}

impl Lend for Shown<'_> {
    fn fill<'a>(&'a self, models: &mut Models<'a>) {
        let offers = self.front.lend();
        models.offers = offers;
        models.notice = self.about.and_then(|about| match about {
            About::Question { tool, .. } => Some(Notice::Question { tool: *tool }),
            About::Download(file) => Some(Notice::Download {
                name: &file.name,
                actions: file.actions,
            }),
            About::Nudge => Some(Notice::Nudge),
            About::Offers => offers.map(Notice::Offers),
        });
    }
}

impl Lends for Smart {
    type Lent<'a> = Shown<'a>;

    fn lend(&self) -> Shown<'_> {
        Shown {
            about: self.appearing.showing(),
            front: &self.front,
        }
    }
}
