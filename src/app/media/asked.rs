//! What the user asks for: carrying out the effects of the pages.

use super::MediaPart;
use crate::media::{Command, Session, SessionId, source};
use crate::pages::Effect;
use crate::pages::media::MediaEffect;
use crate::platform::window::WindowId as PanelId;
use crate::sound::SoundError;

impl MediaPart {
    /// The session that plays a video in the program `process` now.
    pub fn video_in(&self, process: &str) -> Option<SessionId> {
        let mut sessions = self.media.sessions().iter();
        let plays = |session: &&Session| source::plays_video_in(session, process);
        sessions.find(plays).map(Session::id)
    }

    /// Does what a page asked. `panel` is the window of the panel. Returns
    /// whether the effect was one about media.
    pub fn carry_out(&mut self, effect: &Effect, panel: PanelId, now_ms: u64) -> bool {
        match effect {
            Effect::Media { session, command } => self.players.send(*session, *command),
            Effect::SetVolume(volume) => {
                let done = self.output.set_volume(*volume);
                self.check(done, now_ms);
            }
            Effect::SetMuted(muted) => {
                let done = self.output.set_muted(*muted);
                self.check(done, now_ms);
            }
            Effect::MediaPage(effect) => self.page_asked(*effect, panel, now_ms),
            _ => return false,
        }
        true
    }

    fn page_asked(&mut self, effect: MediaEffect, panel: PanelId, now_ms: u64) {
        match effect {
            MediaEffect::Choose(id) => self.choose(id),
            MediaEffect::Scrub { session, to_ms } => self.scrub(session, to_ms, now_ms),
            MediaEffect::Seek { session, to_ms } => self.seek(session, to_ms, now_ms),
            MediaEffect::ScrubCancel => {
                self.media.cancel_scrub();
            }
            MediaEffect::ChooseOutput => {
                let done = self.output.port.choose_output();
                self.check(done, now_ms);
            }
            MediaEffect::Retry => {
                self.players.stop();
                self.watch_players();
                self.named = false;
            }
            MediaEffect::SmallScreen(id) => {
                if self.media.current().map(Session::id) != Some(id) {
                    self.choose(id);
                }
                self.live.ask(panel);
            }
            MediaEffect::WatchLive => self.live.watch(panel, self.lang),
            MediaEffect::StopLive => self.live.stop(),
            MediaEffect::LookAt(view) => self.live.look(view),
        }
    }

    /// The user picked a player. Picking the one that was picked before
    /// lets the panel follow what plays again.
    fn choose(&mut self, id: SessionId) {
        if self.media.chosen() == Some(id) {
            self.media.clear_choice();
        } else {
            self.media.choose(id);
        }
        // Another app may be the current one now.
        self.named = false;
    }

    fn scrub(&mut self, session: SessionId, to_ms: u64, now_ms: u64) {
        if self.media.scrub().is_some() || self.media.begin_scrub(session, now_ms) {
            self.media.scrub_to(to_ms);
        }
    }

    /// The model keeps showing the place that was asked for until the
    /// player confirms it, so nothing jumps back.
    fn seek(&mut self, session: SessionId, to_ms: u64, now_ms: u64) {
        let asked: Option<(SessionId, Command)> = if self.media.scrub().is_some() {
            self.media.scrub_to(to_ms);
            self.media.end_scrub(now_ms)
        } else {
            let command = self.media.seek(session, to_ms, now_ms);
            command.map(|command| (session, command))
        };
        if let Some((session, command)) = asked {
            self.players.send(session, command);
        }
    }

    /// Says what went wrong with the sound, if anything did.
    fn check(&mut self, done: Result<(), SoundError>, now_ms: u64) {
        if let Err(error) = done {
            self.say(error.sentence(self.lang), now_ms);
        }
    }
}
