//! Restraint: when the notch may show something nobody asked for.
//!
//! - One unrequested appearance at a time.
//! - None during focus, full screen or screen sharing. The nudge back to
//!   a focus session is the one exception: the session asked for it.
//! - Every appearance is brief and leaves by itself.
//! - An offer that was dismissed three times in a row, for one app, is no
//!   longer made until the user resets that. Using an offer clears its
//!   count: someone who takes it now and then still wants it.
//! - An offer that fits the app in front is not repeated for that app for
//!   a few minutes, however it left.
//!
//! The host asks with [`Restraint::request`] and draws what
//! [`Restraint::showing`] returns.

use std::collections::BTreeMap;

use super::app;
use super::context::Offer;
use crate::strings::Text;
use crate::theme::smart as tuning;

mod dismissals;
#[cfg(test)]
mod storage_tests;
#[cfg(test)]
mod tests;

pub use dismissals::Dismissals;

/// What an unrequested appearance is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OfferKind {
    /// An offer that fits the app in front.
    Context(Offer),
    /// A download that just finished: open it, keep it or convert it.
    Download,
    /// An AI tool asks something and waits.
    Question,
    /// A distracting app stays in front during a focus session.
    Nudge,
}

impl OfferKind {
    pub const ALL: [Self; 8] = [
        Self::Context(Offer::SmallScreen),
        Self::Context(Offer::Convert),
        Self::Context(Offer::SaveAsPdf),
        Self::Context(Offer::MuteMicrophone),
        Self::Context(Offer::Mirror),
        Self::Download,
        Self::Question,
        Self::Nudge,
    ];

    /// The name of this kind in exports. Never change one: stored
    /// dismissals are found by it.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Context(Offer::SmallScreen) => "small-screen",
            Self::Context(Offer::Convert) => "convert",
            Self::Context(Offer::SaveAsPdf) => "pdf",
            Self::Context(Offer::MuteMicrophone) => "mute",
            Self::Context(Offer::Mirror) => "mirror",
            Self::Download => "download",
            Self::Question => "question",
            Self::Nudge => "nudge",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.id() == id)
    }

    /// How long an appearance of this kind stays before it leaves by itself.
    pub const fn lifetime_ms(self) -> u64 {
        match self {
            Self::Context(_) => tuning::CONTEXT_OFFER_MS,
            Self::Download => tuning::DOWNLOAD_OFFER_MS,
            Self::Question => tuning::QUESTION_NOTICE_MS,
            Self::Nudge => tuning::NUDGE_NOTICE_MS,
        }
    }

    /// How long after leaving the same offer for the same app stays away.
    /// Every download and every question is news, so those are never spaced
    /// out, and a focus session spaces its nudges itself.
    const fn repeat_gap_ms(self) -> u64 {
        match self {
            Self::Context(_) => tuning::OFFER_REPEAT_GAP_MS,
            Self::Download | Self::Question | Self::Nudge => 0,
        }
    }
}

/// What can be done with a download that just finished.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadAction {
    Open,
    /// Put it in the tray of the notch.
    Keep,
    Convert,
}

impl DownloadAction {
    /// The words on the button.
    pub const fn label(self) -> Text {
        match self {
            Self::Open => Text::DownloadOpen,
            Self::Keep => Text::DownloadKeep,
            Self::Convert => Text::OfferConvert,
        }
    }
}

/// The buttons of the offer for a finished download. A file the app cannot
/// convert gets no button that would only fail.
pub const fn download_actions(convertible: bool) -> &'static [DownloadAction] {
    if convertible {
        &[
            DownloadAction::Open,
            DownloadAction::Keep,
            DownloadAction::Convert,
        ]
    } else {
        &[DownloadAction::Open, DownloadAction::Keep]
    }
}

/// What the user is doing, as far as it forbids interruptions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Situation {
    pub focus_running: bool,
    /// The window in front covers a whole screen, as a game or film does.
    pub full_screen: bool,
    pub screen_sharing: bool,
}

impl Situation {
    /// Why nothing may appear unrequested right now, if anything forbids it.
    pub const fn refusal(self) -> Option<Refusal> {
        if self.focus_running {
            Some(Refusal::Focus)
        } else if self.full_screen {
            Some(Refusal::FullScreen)
        } else if self.screen_sharing {
            Some(Refusal::ScreenSharing)
        } else {
            None
        }
    }

    /// The same for one kind of appearance. The user started the focus
    /// session, and the nudge is a part of it.
    pub const fn refusal_of(self, kind: OfferKind) -> Option<Refusal> {
        let focus_running = self.focus_running && !matches!(kind, OfferKind::Nudge);
        Self {
            focus_running,
            ..self
        }
        .refusal()
    }
}

/// Why an appearance was not allowed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Focus,
    FullScreen,
    ScreenSharing,
    /// The user dismissed this offer for this app too often.
    Silenced,
    /// Something else is on screen already.
    AnotherShowing,
    /// This offer was on screen for this app a moment ago.
    ShownRecently,
}

/// An unrequested appearance that is on screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Appearance {
    pub kind: OfferKind,
    /// The app it is about, as [`app::key`] names it; empty when unknown.
    pub app: String,
    pub shown_at_ms: u64,
    pub expires_at_ms: u64,
}

impl Appearance {
    /// How long it still stays, for an indicator that runs out.
    pub const fn remaining_ms(&self, now_ms: u64) -> u64 {
        self.expires_at_ms.saturating_sub(now_ms)
    }
}

/// Keeps unrequested appearances rare. One per running app.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Restraint {
    dismissals: Dismissals,
    showing: Option<Appearance>,
    /// When offers last left the screen, to space out repeats. Not stored:
    /// after a restart an offer may simply come back sooner.
    left_at_ms: BTreeMap<(OfferKind, String), u64>,
}

impl Restraint {
    /// Starts with the dismissals that storage kept from earlier runs.
    pub fn new(dismissals: Dismissals) -> Self {
        Self {
            dismissals,
            ..Self::default()
        }
    }

    /// Asks to show an offer for the app `process`. `Ok` means it is on
    /// screen now, also when it already was.
    pub fn request(
        &mut self,
        kind: OfferKind,
        process: &str,
        situation: Situation,
        now_ms: u64,
    ) -> Result<(), Refusal> {
        self.update(situation, now_ms);
        if let Some(refusal) = situation.refusal_of(kind) {
            return Err(refusal);
        }
        let key = (kind, app::key(process).unwrap_or_default());
        if self.dismissals.is_silenced_key(&key) {
            return Err(Refusal::Silenced);
        }
        match &self.showing {
            Some(showing) if showing.kind == kind && showing.app == key.1 => return Ok(()),
            Some(_) => return Err(Refusal::AnotherShowing),
            None => {}
        }
        let recent = self
            .left_at_ms
            .get(&key)
            .is_some_and(|left| now_ms.saturating_sub(*left) < kind.repeat_gap_ms());
        if recent {
            return Err(Refusal::ShownRecently);
        }
        self.showing = Some(Appearance {
            kind,
            app: key.1,
            shown_at_ms: now_ms,
            expires_at_ms: now_ms.saturating_add(kind.lifetime_ms()),
        });
        Ok(())
    }

    /// Takes the appearance off screen when its time is up or the situation
    /// no longer allows it, and returns what remains. Call it when the
    /// situation changes and at [`Appearance::expires_at_ms`].
    pub fn update(&mut self, situation: Situation, now_ms: u64) -> Option<&Appearance> {
        let over = self.showing.as_ref().is_some_and(|showing| {
            situation.refusal_of(showing.kind).is_some() || now_ms >= showing.expires_at_ms
        });
        if over {
            self.leave(now_ms);
        }
        self.showing.as_ref()
    }

    /// What is on screen, as of the last call that passed the time.
    pub const fn showing(&self) -> Option<&Appearance> {
        self.showing.as_ref()
    }

    /// The user waved the appearance away. Three times in a row silences it.
    pub fn dismiss(&mut self, now_ms: u64) {
        if let Some(left) = self.leave(now_ms) {
            self.dismissals.count_key((left.kind, left.app));
        }
    }

    /// The user took the offer.
    pub fn accept(&mut self, now_ms: u64) {
        if let Some(left) = self.leave(now_ms) {
            self.dismissals.forgive_key(&(left.kind, left.app));
        }
    }

    /// The offer no longer fits, for example because another app came in
    /// front. This says nothing about what the user wants.
    pub fn withdraw(&mut self, now_ms: u64) {
        self.leave(now_ms);
    }

    /// The dismissals, for storage and for the Privacy page.
    pub const fn dismissals(&self) -> &Dismissals {
        &self.dismissals
    }

    /// Forgets every dismissal, so each offer is made again.
    pub fn reset(&mut self) {
        self.dismissals.reset();
        self.left_at_ms.clear();
    }

    fn leave(&mut self, now_ms: u64) -> Option<Appearance> {
        let left = self.showing.take()?;
        self.left_at_ms
            .retain(|(kind, _), at| now_ms.saturating_sub(*at) < kind.repeat_gap_ms());
        if left.kind.repeat_gap_ms() > 0 {
            self.left_at_ms
                .insert((left.kind, left.app.clone()), now_ms);
        }
        Some(left)
    }
}
