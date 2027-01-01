//! The widgets of the running app: their folder, their sources, and what
//! the widgets page asks for.
//!
//! What the run loop has to call, all on the window's thread:
//!
//! - [`WidgetSources::set_wanted`] whenever the host's wants change, with
//!   whether they hold `Want::Widgets`.
//! - [`WidgetSources::tick`] after that, and again at the moment it gives
//!   back. It never waits for a server: a thread of its own fetches.
//! - [`WidgetSources::poll`] after `wake`, which that thread calls.
//! - [`WidgetSources::apply`] for every `Effect::Widgets`.
//! - [`WidgetSources::reload`] when a tool changed the folder.
//!
//! The page is lent [`WidgetSources::board`]. A frame is wanted after any
//! call that gives back `true`.

mod folder;
mod refresh;

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::sync::Arc;

use crate::ai::hub::Hub;
use crate::net::{FetchError, Fetcher, Request, Response};
use crate::pages::widgets::{Values, WidgetsEffect};
use crate::storage::DataDir;
use crate::strings::{Lang, Text};
use crate::widgets::board::Board;
use crate::widgets::layout::{HitAction, View, layout};
use crate::widgets::local::checklist;
use crate::widgets::local::system::CpuMeter;
use crate::widgets::model::{Source, WidgetId};
use crate::widgets::shipped;
use crate::widgets::source::{Schedule, Worker};
use crate::widgets::store;

/// How many files with the same name can be set aside.
const ASIDE_MAX: u32 = 99;

/// Wakes the window's thread when an answer is in.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// The fetcher of the ports, as the fetching thread takes it.
struct Shared(Arc<dyn Fetcher + Send + Sync>);

impl Fetcher for Shared {
    fn get(&self, request: &Request<'_>) -> Result<Response, FetchError> {
        self.0.get(request)
    }
}

/// Which widget asked which address.
type Asked = (WidgetId, String);

pub struct WidgetSources {
    dir: DataDir,
    lang: Lang,
    fetcher: Arc<dyn Fetcher + Send + Sync>,
    wake: Wake,
    /// Started with the first request.
    worker: Option<Worker<Asked>>,
    board: Board,
    loaded: bool,
    wanted: bool,
    /// The folder holds a widget, as of the last look.
    any: bool,
    /// When each source on a server may be asked again. Kept when a
    /// widget goes, so replacing a file is no way around the interval.
    schedules: BTreeMap<WidgetId, (Source, Schedule)>,
    /// When each source on this computer is read again.
    due: BTreeMap<WidgetId, u64>,
    /// The widgets whose file is no longer good: they show what they had.
    stale: BTreeSet<WidgetId>,
    meter: CpuMeter,
}

impl WidgetSources {
    pub fn new(
        dir: DataDir,
        lang: Lang,
        fetcher: Arc<dyn Fetcher + Send + Sync>,
        wake: Wake,
    ) -> Self {
        Self {
            dir,
            lang,
            fetcher,
            wake,
            worker: None,
            board: Board::default(),
            loaded: false,
            wanted: false,
            any: false,
            schedules: BTreeMap::new(),
            due: BTreeMap::new(),
            stale: BTreeSet::new(),
            meter: CpuMeter::new(),
        }
    }

    /// The sentences from now on are in `lang`.
    pub fn set_lang(&mut self, lang: Lang) {
        self.lang = lang;
    }

    /// Nothing until the folder has been read.
    pub fn board(&self) -> Option<&Board> {
        self.loaded.then_some(&self.board)
    }

    /// Looks whether there is a widget at all, without reading any.
    /// Returns whether the answer changed.
    pub fn look(&mut self) -> bool {
        let any = store::any(&self.dir);
        std::mem::replace(&mut self.any, any) != any
    }

    pub const fn has_any(&self) -> bool {
        self.any
    }

    /// Starts or stops the sources. The folder is read again each time the
    /// widgets come into view: the user may have edited a file.
    pub fn set_wanted(&mut self, wanted: bool, now_ms: u64) -> bool {
        let came = wanted && !self.wanted;
        self.wanted = wanted;
        if came {
            self.reload(now_ms);
        }
        came
    }

    fn start(&mut self) -> io::Result<&Worker<Asked>> {
        if self.worker.is_none() {
            let wake = Arc::clone(&self.wake);
            let fetcher = Shared(Arc::clone(&self.fetcher));
            self.worker = Some(Worker::start(fetcher, move || wake())?);
        }
        self.worker
            .as_ref()
            .ok_or_else(|| io::ErrorKind::Other.into())
    }

    /// Carries out what the page asked. `hub` hears of a pressed button.
    pub fn apply(&mut self, effect: &WidgetsEffect, hub: &mut Hub, now_ms: u64) -> bool {
        match effect {
            WidgetsEffect::Report { widget, action } => {
                self.report(widget, action, hub, now_ms);
                false
            }
            WidgetsEffect::Tick { widget, check } => self.tick_off(widget, check, now_ms),
            WidgetsEffect::Add { shipped, values } => {
                self.add(shipped, values, now_ms);
                true
            }
            WidgetsEffect::Remove(shipped) => {
                self.remove(shipped, now_ms);
                true
            }
        }
    }

    /// Tells the tools of a button, when the widget still has it.
    fn report(&self, widget: &WidgetId, action: &str, hub: &mut Hub, now_ms: u64) {
        let Some(card) = self.board.card(widget) else {
            return;
        };
        let view = View {
            data: card.data.as_ref(),
            ticks: &card.ticks,
            lang: self.lang,
        };
        let wanted = HitAction::Report(action.to_owned());
        let has = layout(&card.widget, &view)
            .hits
            .iter()
            .any(|hit| hit.action == wanted);
        if has {
            hub.widget_action(widget.as_str(), action, now_ms);
        }
    }

    fn tick_off(&mut self, widget: &WidgetId, check: &str, now_ms: u64) -> bool {
        let failed = Text::WidgetNotSaved.get(self.lang);
        let Some(card) = self.board.cards.iter_mut().find(|c| &c.widget.id == widget) else {
            return false;
        };
        match checklist::toggle(&self.dir, &card.widget, check) {
            Ok(ticks) => {
                card.data = Some(checklist::data(&card.widget, &ticks));
                card.ticks = ticks;
                card.trouble = card.trouble.take().filter(|sentence| sentence != failed);
                card.good_ms = Some(now_ms);
            }
            Err(_) => card.trouble = Some(failed.to_owned()),
        }
        true
    }

    /// Puts a widget that comes with the app into the folder. A file that
    /// has its name is set aside first, never written over.
    fn add(&mut self, id: &str, values: &Values, now_ms: u64) {
        let values: Vec<(&str, &str)> = values
            .0
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect();
        let file = shipped::find(id).and_then(|found| found.with_params(&values).ok());
        let saved = match file {
            Some(text) if self.set_aside(id) => store::set(&self.dir, &text, self.lang)
                .map(|_| ())
                .map_err(|error| error.sentence(self.lang)),
            _ => Err(Text::WidgetNotSaved.get(self.lang).to_owned()),
        };
        self.reload(now_ms);
        self.board.problem = saved.err();
    }

    fn remove(&mut self, id: &str, now_ms: u64) {
        let gone = shipped::find(id).is_some() && self.set_aside(id);
        self.reload(now_ms);
        let failed = Text::WidgetNotRemoved.get(self.lang);
        self.board.problem = (!gone).then(|| failed.to_owned());
    }

    /// Renames the file of the widget `id`, when there is one, so that it
    /// no longer counts as a widget. Returns whether the name is free now.
    fn set_aside(&self, id: &str) -> bool {
        let Some(id) = WidgetId::parse(id) else {
            return false;
        };
        let name = store::file_name(&id);
        let there = self.dir.path(&name).is_ok_and(|path| path.exists());
        !there
            || (1..=ASIDE_MAX).any(|number| {
                let aside = format!("{name}.removed-{number}");
                self.dir.move_new(&name, &aside).unwrap_or(false)
            })
    }
}
