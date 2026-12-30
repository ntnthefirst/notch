//! The session, the timer and what the system view shows, for the focus
//! and system page.

use super::{World, known};
use crate::appicons::{AppIdentity, Tile, brand};
use crate::dev::sample::{Moment, State, focus, system};
use crate::media::source;
use crate::pages::focus::{Apps, FocusBoard, Named, SystemBoard};
use crate::system::brightness::Refusal;
use crate::system::launcher;

impl World {
    /// A focus session without its timer, going on or paused.
    #[must_use]
    pub fn with_focus(mut self, state: State) -> Self {
        self.focus = known(focus::sample(state, self.lang)).session;
        self
    }

    /// The timer for the tea, at the moment the samples are made for.
    #[must_use]
    pub fn with_timer(mut self, paused: bool) -> Self {
        self.timer = known(focus::sample(State::Full, self.lang)).timer;
        let now = Moment::unix_ms();
        if let Some(timer) = self.timer.as_mut().filter(|_| paused) {
            timer.pause(now);
        }
        self
    }

    /// How a long session went, and the last hint it gave.
    #[must_use]
    pub fn with_summary(mut self) -> Self {
        let sample = known(focus::sample(State::Busy, self.lang));
        self.focus_board = Some(FocusBoard {
            summary: sample.ended,
            ..FocusBoard::default()
        });
        self
    }

    /// The hint that an app has been in front for a while.
    #[must_use]
    pub fn with_nudge(mut self) -> Self {
        let sample = known(focus::sample(State::Busy, self.lang));
        let tile = sample.nudge.as_ref().map(|nudge| mark_of(&nudge.app));
        self.focus_board = Some(FocusBoard {
            nudge: sample.nudge,
            nudge_tile: tile,
            back: Some(crate::calls::WindowId(1)),
            ..FocusBoard::default()
        });
        self
    }

    /// The screens, battery, apps and window in front of a sample, with a
    /// microphone and the volume of the world.
    #[must_use]
    pub fn with_system(mut self, state: State) -> Self {
        let sample = known(system::sample(state, self.lang));
        let failed = sample.screens.iter().find_map(|screen| {
            let refusal = screen.brightness.err()?;
            (refusal == Refusal::Failed).then(|| refusal.text().get(self.lang).to_owned())
        });
        let apps = match sample.catalog.clone() {
            Some(catalog) => Apps::Ready(catalog),
            None => Apps::Failed(launcher::LIST_FAILED.get(self.lang).to_owned()),
        };
        let tiles = match &apps {
            Apps::Ready(catalog) => catalog
                .apps()
                .iter()
                .map(|app| (app.id.clone(), Tile::Generic))
                .collect(),
            Apps::Loading | Apps::Failed(_) => Vec::new(),
        };
        let process = sample.front.process;
        self.system = Some(SystemBoard {
            tiles,
            front: Some(Named {
                name: source::name(process),
                tile: mark_of(process),
            }),
            battery: sample.power.battery,
            saver: sample.power.saver,
            screens: sample.screens.clone(),
            microphone_muted: Some(false),
            apps,
            quick: sample.quick(),
            level_note: failed,
            ..SystemBoard::default()
        });
        self
    }
}

/// The tile a program has before Windows was asked for its icon.
fn mark_of(process: &str) -> Tile {
    let app = AppIdentity::Program(process.to_owned());
    brand::find(&app).map_or(Tile::Generic, Tile::Brand)
}
