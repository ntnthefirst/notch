//! The things that show on the small notch though nobody asked: a question
//! that waits, a finished download, the nudge of a focus session. And the
//! offer for the app in front, once the user has brought the notch up.
//!
//! All of them go through one [`Restraint`], so there is one at a time,
//! each leaves by itself, and what was waved away three times stays away.
//! What may not show yet waits here: a question and a nudge for as long as
//! they are there, a download for a minute.

use std::collections::BTreeSet;
use std::fmt;
use std::path::PathBuf;

use crate::ai::Tool;
use crate::ai::hub::QuestionView;
use crate::smart::context::Offer;
use crate::smart::downloads::is_convertible;
use crate::smart::restraint::{
    Dismissals, DownloadAction, OfferKind, Refusal, Restraint, Situation, download_actions,
};
use crate::theme::smart::DOWNLOAD_FRESH_MS;

#[cfg(test)]
mod tests;

/// A finished download.
#[derive(Clone, PartialEq, Eq)]
pub struct Arrived {
    pub path: PathBuf,
    pub name: String,
    pub actions: &'static [DownloadAction],
    at_ms: u64,
}

impl Arrived {
    /// `keeps` is whether there is a tray to keep or convert it in.
    pub fn new(path: PathBuf, keeps: bool, at_ms: u64) -> Self {
        let name = path.file_name().unwrap_or_default();
        Self {
            name: name.to_string_lossy().into_owned(),
            actions: if keeps {
                download_actions(is_convertible(&path))
            } else {
                &[DownloadAction::Open]
            },
            path,
            at_ms,
        }
    }
}

/// Without the name, which is the user's.
impl fmt::Debug for Arrived {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Arrived")
            .field("actions", &self.actions)
            .finish_non_exhaustive()
    }
}

/// What shows now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum About {
    Question {
        id: u64,
        tool: Option<Tool>,
    },
    Download(Arrived),
    Nudge,
    /// What fits the app in front.
    Offers,
}

/// How things stand at the moment of the call.
#[derive(Clone, Copy)]
pub struct Facts<'a> {
    pub now_ms: u64,
    pub situation: Situation,
    /// The questions that wait for an answer, oldest first. Empty while
    /// there is no page to answer them on.
    pub questions: &'a [&'a QuestionView],
    /// There is a nudge, and the user is still in that app.
    pub nudged: bool,
    /// The panel is open: whatever there is to say stands on its pages.
    pub open: bool,
    /// And it is open on the page with the questions.
    pub reads_questions: bool,
    /// Something else stands on the small notch: a reminder.
    pub taken: bool,
}

/// One per running app.
#[derive(Default)]
pub struct Appearing {
    restraint: Restraint,
    showing: Option<About>,
    download: Option<Arrived>,
    /// The app a nudge is about that has not shown yet.
    nudge: Option<String>,
    /// The questions that need not be said again.
    said: BTreeSet<u64>,
}

impl Appearing {
    /// Starts with what the user waved away in earlier runs.
    pub fn new(dismissals: Dismissals) -> Self {
        Self {
            restraint: Restraint::new(dismissals),
            ..Self::default()
        }
    }

    pub const fn showing(&self) -> Option<&About> {
        self.showing.as_ref()
    }

    /// Whether what shows came by itself. The notch stays out for it.
    pub const fn came_by_itself(&self) -> bool {
        matches!(
            self.showing,
            Some(About::Question { .. } | About::Download(_) | About::Nudge)
        )
    }

    pub const fn dismissals(&self) -> &Dismissals {
        self.restraint.dismissals()
    }

    /// Whether the user waved this offer away too often for this app.
    pub fn is_silenced(&self, offer: Offer, process: &str) -> bool {
        self.dismissals()
            .is_silenced(OfferKind::Context(offer), process)
    }

    /// When there is something to do though nothing happens.
    pub fn due(&self) -> Option<u64> {
        self.restraint.showing().map(|shown| shown.expires_at_ms)
    }

    /// A download has finished. Of several only the newest counts.
    pub fn downloaded(&mut self, arrived: Arrived) {
        self.download = Some(arrived);
    }

    /// The downloads are no longer followed.
    pub fn forget_downloads(&mut self, now_ms: u64) {
        self.download = None;
        if matches!(self.showing, Some(About::Download(_))) {
            self.withdraw(now_ms);
        }
    }

    /// The focus session has a nudge about this app.
    pub fn nudge(&mut self, app: String) {
        self.nudge = Some(app);
    }

    /// Takes away what had its time, may no longer show, or is about
    /// something that is over. Returns whether anything left.
    pub fn leave(&mut self, facts: &Facts<'_>) -> bool {
        let Some(about) = &self.showing else {
            return false;
        };
        let holds = match about {
            About::Question { id, .. } => facts.questions.iter().any(|asked| asked.id == *id),
            About::Nudge => facts.nudged,
            About::Download(_) | About::Offers => true,
        };
        if facts.open || !holds {
            self.withdraw(facts.now_ms);
            return true;
        }
        let stays = self.restraint.update(facts.situation, facts.now_ms);
        if stays.is_some() {
            return false;
        }
        self.showing = None;
        true
    }

    /// Shows the next thing that waits, when it may. Returns whether
    /// anything came.
    pub fn come(&mut self, facts: &Facts<'_>) -> bool {
        self.forget_what_is_over(facts);
        if facts.open || facts.taken || self.showing.is_some() {
            return false;
        }
        self.showing = self
            .ask(facts)
            .or_else(|| self.nudge_back(facts))
            .or_else(|| self.offer_download(facts));
        self.showing.is_some()
    }

    fn forget_what_is_over(&mut self, facts: &Facts<'_>) {
        let waits = |id: &u64| facts.questions.iter().any(|asked| asked.id == *id);
        self.said.retain(waits);
        if facts.reads_questions {
            self.said
                .extend(facts.questions.iter().map(|asked| asked.id));
        }
        if !facts.nudged {
            self.nudge = None;
        }
        let is_old =
            |arrived: &Arrived| facts.now_ms.saturating_sub(arrived.at_ms) > DOWNLOAD_FRESH_MS;
        if self.download.as_ref().is_some_and(is_old) {
            self.download = None;
        }
    }

    fn ask(&mut self, facts: &Facts<'_>) -> Option<About> {
        loop {
            let mut waiting = facts.questions.iter();
            let asked = waiting.find(|asked| !self.said.contains(&asked.id))?;
            let code = asked.tool.map_or("", Tool::code);
            let kind = OfferKind::Question;
            let answer = self
                .restraint
                .request(kind, code, facts.situation, facts.now_ms);
            if !matches!(answer, Ok(()) | Err(Refusal::Silenced)) {
                return None;
            }
            // One call for all a tool asks at once: they stand together on
            // the page.
            let same = facts.questions.iter().filter(|one| one.tool == asked.tool);
            self.said.extend(same.map(|one| one.id));
            if answer.is_ok() {
                return Some(About::Question {
                    id: asked.id,
                    tool: asked.tool,
                });
            }
        }
    }

    fn nudge_back(&mut self, facts: &Facts<'_>) -> Option<About> {
        let app = self.nudge.as_deref()?;
        let kind = OfferKind::Nudge;
        let answer = self
            .restraint
            .request(kind, app, facts.situation, facts.now_ms);
        match answer {
            Ok(()) => self.nudge.take().map(|_| About::Nudge),
            Err(Refusal::Silenced) => {
                self.nudge = None;
                None
            }
            Err(_) => None,
        }
    }

    fn offer_download(&mut self, facts: &Facts<'_>) -> Option<About> {
        self.download.as_ref()?;
        let kind = OfferKind::Download;
        // Which program put it there is not known, so there is one count.
        let answer = self
            .restraint
            .request(kind, "", facts.situation, facts.now_ms);
        match answer {
            Ok(()) => self.download.take().map(About::Download),
            Err(Refusal::Silenced) => {
                self.download = None;
                None
            }
            Err(_) => None,
        }
    }

    /// The user brought the notch up while `offer` fits the app `process`.
    /// Returns whether it shows.
    pub fn offer(&mut self, offer: Offer, process: &str, facts: &Facts<'_>) -> bool {
        if facts.open || facts.taken || self.showing.is_some() {
            return false;
        }
        let kind = OfferKind::Context(offer);
        let answer = self
            .restraint
            .request(kind, process, facts.situation, facts.now_ms);
        if answer.is_ok() {
            self.showing = Some(About::Offers);
        }
        answer.is_ok()
    }

    /// The user went along with what shows, and gets it to act on.
    pub fn taken(&mut self, now_ms: u64) -> Option<About> {
        self.restraint.accept(now_ms);
        self.showing.take()
    }

    /// The user waved away what shows.
    pub fn dismiss(&mut self, now_ms: u64) {
        self.restraint.dismiss(now_ms);
        self.showing = None;
    }

    /// The notch left the screen with an offer on it.
    pub fn hidden(&mut self, now_ms: u64) {
        if self.showing == Some(About::Offers) {
            self.withdraw(now_ms);
        }
    }

    fn withdraw(&mut self, now_ms: u64) {
        self.restraint.withdraw(now_ms);
        self.showing = None;
    }

    /// Forgets what was waved away.
    pub fn reset(&mut self) {
        self.restraint.reset();
    }
}
