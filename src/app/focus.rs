//! The part of the app behind the focus and system page: it keeps the
//! session, the timer and what the system view shows, and carries out what
//! the page asks for.
//!
//! What the run loop has to do, and when:
//!
//! - make one [`FocusPart`] with the ports and a `wake` that posts a
//!   message to the window; on that message call [`FocusPart::receive`];
//! - tell it the scale of the display with [`FocusPart::set_scale`], and
//!   call [`FocusPart::release`] when the panel is gone from the screen;
//! - carry out [`Effect::ShowApp`] as for any page: the nudge sends it;
//! - lend [`FocusPart::session`], [`FocusPart::timer`],
//!   [`FocusPart::board`] and [`FocusPart::system`] to the pages, and
//!   [`FocusPart::sound`] unless another part already lends the volume;
//! - hand [`Effect::Focus`] to [`FocusPart::apply`] and carry out what it
//!   hands back;
//! - while `Want::System` is on, hand [`Effect::SetVolume`] and
//!   [`Effect::SetMuted`] to it too, with the port of
//!   [`MediaPart::sound`](crate::app::media::MediaPart::sound), and not to
//!   the media part: a failure then shows on the page that was used;
//! - call [`FocusPart::show`] when `Want::System` comes and goes, and while
//!   it is on, [`FocusPart::sound_changed`], [`FocusPart::power_changed`],
//!   [`FocusPart::screens_changed`] and [`FocusPart::set_video`] as they
//!   happen;
//! - call [`FocusPart::front_changed`] for every foreground notice, and
//!   [`FocusPart::tick`] at [`FocusPart::next_wake_ms`], also while the
//!   panel is hidden;
//! - give every notification to [`FocusPart::hold`] first, and after a tick
//!   or an effect collect [`FocusPart::take_released`].
//!
//! `now_ms` is the clock the pages are lent. It has to go on while the PC
//! sleeps.

mod apps;
mod system;
mod worker;

#[cfg(test)]
#[cfg(feature = "dev")]
mod tests;

use std::path::PathBuf;
use std::sync::Arc;

use crate::appicons::system::MakeFetch;
use crate::focus::{Countdown, HeldNotification, Nudge, NudgeRules, Phase, Session};
use crate::media::SessionId;
use crate::pages::Effect;
use crate::pages::context::Sound as Level;
use crate::pages::focus::{FocusBoard, FocusEffect, SystemBoard};
use crate::smart::front::{Front, FrontWindow};
use crate::sound::Sound;
use crate::strings::Lang;
use crate::system::battery::Tracker;
use crate::system::dimmer::Dimmer;
use crate::system::installed::Installed;
use crate::system::meters::Meters;
use crate::system::quick::Action;
use crate::theme::focus::EXTEND_MS;
use apps::Tiles;
use worker::Worker;

/// Has the run loop look at what a worker found.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// What this part reaches the PC through. The sound port belongs to
/// another part and is handed in where it is needed.
pub struct FocusPorts {
    pub dimmer: Box<dyn Dimmer>,
    pub meters: Box<dyn Meters>,
    pub installed: Arc<dyn Installed>,
    pub opener: Arc<dyn crate::opener::Opener>,
    pub front: Arc<dyn Front>,
    pub icons: Arc<MakeFetch>,
}

/// A quick action another part of the app has to carry out.
#[derive(Clone, PartialEq, Eq)]
pub struct Handed {
    pub action: Action,
    /// The window it is for.
    pub window: FrontWindow,
    /// The files selected in it.
    pub files: Vec<PathBuf>,
    /// The session that plays a video in it.
    pub video: Option<SessionId>,
}

/// Without the files, whose names are the user's.
impl std::fmt::Debug for Handed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Handed")
            .field("action", &self.action)
            .field("files", &self.files.len())
            .finish_non_exhaustive()
    }
}

pub struct FocusPart {
    lang: Lang,
    session: Option<Session>,
    timer: Option<Countdown>,
    rules: NudgeRules,
    board: FocusBoard,
    /// The session length the settings have chosen.
    length: usize,
    /// Notifications a session gave back, until they are collected.
    released: Vec<HeldNotification>,
    system: SystemBoard,
    sound: Option<Level>,
    meters: Box<dyn Meters>,
    power: Tracker,
    front: Arc<dyn Front>,
    /// The last window of another program that was in front.
    window: Option<FrontWindow>,
    selected: Vec<PathBuf>,
    /// What plays a video in that window.
    video: Option<SessionId>,
    /// The system view is on screen.
    showing: bool,
    tiles: Tiles,
    /// The last window in front that does not distract.
    work: Option<crate::calls::WindowId>,
    worker: Worker,
}

impl FocusPart {
    pub fn new(ports: FocusPorts, lang: Lang, wake: Wake) -> Self {
        let tiles = Tiles::new(ports.icons, Arc::clone(&wake));
        let worker = Worker::start(
            ports.dimmer,
            ports.installed,
            ports.opener,
            &ports.front,
            wake,
        );
        Self {
            lang,
            session: None,
            timer: None,
            rules: NudgeRules::default(),
            board: FocusBoard::default(),
            length: 0,
            released: Vec::new(),
            system: SystemBoard::default(),
            sound: None,
            meters: ports.meters,
            power: Tracker::new(),
            front: ports.front,
            window: None,
            selected: Vec::new(),
            video: None,
            showing: false,
            tiles,
            work: None,
            worker,
        }
    }

    /// The sentences from now on are in `lang`.
    pub fn set_lang(&mut self, lang: Lang) {
        self.lang = lang;
    }

    pub const fn session(&self) -> Option<&Session> {
        self.session.as_ref()
    }

    pub const fn timer(&self) -> Option<&Countdown> {
        self.timer.as_ref()
    }

    pub const fn board(&self) -> &FocusBoard {
        &self.board
    }

    pub const fn system(&self) -> &SystemBoard {
        &self.system
    }

    pub const fn sound(&self) -> Option<Level> {
        self.sound
    }

    /// The apps that draw a nudge, for the sessions from now on.
    pub fn set_rules(&mut self, rules: NudgeRules) {
        self.rules = rules;
    }

    /// The session length of the settings, for the page.
    pub fn set_length(&mut self, length: usize) {
        self.length = length;
        self.board.length = length;
    }

    /// Carries out what the page asked. What another part has to do comes
    /// back.
    pub fn apply(&mut self, effect: &Effect, now_ms: u64, sound: &mut dyn Sound) -> Option<Handed> {
        match effect {
            Effect::SetVolume(volume) => {
                let done = sound.set_volume(*volume);
                self.after_sound(done, sound);
            }
            Effect::SetMuted(muted) => {
                let done = sound.set_muted(*muted);
                self.after_sound(done, sound);
            }
            Effect::Focus(wish) => return self.wish(wish, now_ms, sound),
            _ => {}
        }
        None
    }

    fn wish(&mut self, wish: &FocusEffect, now_ms: u64, sound: &mut dyn Sound) -> Option<Handed> {
        match wish {
            FocusEffect::Start(length) => self.start(*length, now_ms),
            FocusEffect::Pause => {
                if let Some(session) = &mut self.session {
                    session.pause(now_ms);
                    self.board.nudge = None;
                }
            }
            FocusEffect::Resume => {
                if let Some(session) = &mut self.session {
                    session.resume(now_ms);
                    self.watch_front(now_ms);
                }
            }
            FocusEffect::Extend => {
                if let Some(session) = &mut self.session {
                    session.extend(EXTEND_MS, now_ms);
                }
            }
            FocusEffect::Stop => self.finish(now_ms),
            FocusEffect::Dismiss => self.board.summary = None,
            FocusEffect::IgnoreNudge => self.board.nudge = None,
            FocusEffect::Search(typed) => self.search(&typed.0),
            FocusEffect::StartTimer(length) => {
                self.timer = Some(Countdown::start(*length, now_ms));
            }
            FocusEffect::PauseTimer => {
                if let Some(timer) = &mut self.timer {
                    timer.pause(now_ms);
                }
            }
            FocusEffect::ResumeTimer => {
                if let Some(timer) = &mut self.timer {
                    timer.resume(now_ms);
                }
            }
            FocusEffect::StopTimer => self.timer = None,
            FocusEffect::SetBrightness { screen, percent } => {
                self.dim(*screen, *percent);
            }
            FocusEffect::Open(app) => self.open(&app.0),
            FocusEffect::Quick(action) => return self.quick(*action, sound),
        }
        None
    }

    fn start(&mut self, length_ms: u64, now_ms: u64) {
        if self.session.is_some() {
            return;
        }
        self.board = self.fresh_board();
        self.session = Some(Session::start(length_ms, self.rules.clone(), now_ms));
        self.watch_front(now_ms);
    }

    fn finish(&mut self, now_ms: u64) {
        if let Some(session) = self.session.take() {
            let ended = session.finish(now_ms);
            self.released.extend(ended.released);
            self.board = FocusBoard {
                summary: Some(ended.summary),
                ..self.fresh_board()
            };
        }
    }

    fn fresh_board(&self) -> FocusBoard {
        FocusBoard {
            length: self.length,
            ..FocusBoard::default()
        }
    }

    /// Holds back a notification of the app `process` while a session
    /// lasts. Returns whether it did.
    pub fn hold(&mut self, process: &str, id: u64) -> bool {
        let Some(session) = &mut self.session else {
            return false;
        };
        session.hold(process, id);
        true
    }

    /// The notifications that waited for the end of a session.
    pub fn take_released(&mut self) -> Vec<HeldNotification> {
        std::mem::take(&mut self.released)
    }

    /// Tells the session which window is in front, and gives the nudge
    /// when one is due now.
    fn watch_front(&mut self, now_ms: u64) -> Option<Nudge> {
        let session = self.session.as_mut()?;
        let current = self.front.current();
        let process = current.as_ref().map(|front| front.process.as_str());
        // A hint about an app the user left has done its work.
        if let Some(nudge) = &self.board.nudge {
            if process.and_then(crate::smart::app::key).as_ref() != Some(&nudge.app) {
                self.board.nudge = None;
            }
        }
        let nudge = session.foreground(process, now_ms);
        if let Some(front) = &current {
            if !front.process.is_empty() && !self.rules.is_distracting(&front.process) {
                self.work = Some(crate::calls::WindowId(front.window.raw()));
            }
        }
        if let Some(nudge) = &nudge {
            self.board.nudge = Some(nudge.clone());
            self.board.back = self.work;
            let process = process.unwrap_or_default();
            self.board.nudge_tile = Some(self.tiles.program(process));
        }
        nudge
    }

    /// Takes up what time brought: a session that is over, a nudge that is
    /// due. A nudge comes back once, for the small notch.
    pub fn tick(&mut self, now_ms: u64) -> Option<Nudge> {
        let over = self
            .session
            .as_ref()
            .is_some_and(|session| session.phase(now_ms) == Phase::Done);
        if over {
            self.finish(now_ms);
            return None;
        }
        let due = self.session.as_ref().and_then(Session::next_nudge_at_ms);
        match due {
            Some(due) if due <= now_ms => self.watch_front(now_ms),
            _ => None,
        }
    }

    /// The next moment at which [`FocusPart::tick`] has something to do,
    /// and at which a timer runs out.
    pub fn next_wake_ms(&self, now_ms: u64) -> Option<u64> {
        let session = self.session.as_ref();
        let ends = session.and_then(Session::ends_at_ms);
        let nudge = session.and_then(Session::next_nudge_at_ms);
        let timer = self.timer.as_ref().and_then(Countdown::ends_at_ms);
        let timer = timer.filter(|end| *end > now_ms);
        [ends, nudge, timer].into_iter().flatten().min()
    }
}
