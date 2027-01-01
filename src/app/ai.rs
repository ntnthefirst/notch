//! The AI tools, for every page that shows them. It reads what they do
//! and ask out of the hub the pipe writes into, carries out what the user
//! picked, and links and unlinks on a thread of its own.
//!
//! # What the run loop calls, and when
//!
//! 1. [`AiPart::new`] once, on the thread of the panel, with the hub that
//!    [`Requests::serve`](crate::app::requests::Requests::serve) answers
//!    from, the roots of [`Ports::ai_tools`](crate::ports::Ports) and the
//!    path of the program. `wake` posts a message to that thread; on it
//!    the run loop calls [`AiPart::heard`] and draws when it is true.
//! 2. `heard` also after every request the pipe answered, so that the
//!    small notch knows of a question while the panel is closed.
//! 3. [`AiPart::follow`] with the wants of the host: after every frame and
//!    after all input. It looks up the links when the page comes on screen
//!    and returns whether something has to be drawn.
//! 4. [`AiPart::carry_out`] with every [`AiEffect`] that comes back from
//!    the host; the panel is drawn again after one.
//! 5. [`AiPart::lend`] for every frame, into the models of the context.
//! 6. [`AiPart::due`] says when to call `heard` again though nothing
//!    happened: a question or a notice runs out.
//!
//! Dropping the part waits for a change of a link that is being made.

mod links;
#[cfg(test)]
#[cfg(feature = "dev")]
mod tests;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use links::{Job, Links, Told};

use crate::ai::Tool;
use crate::ai::hub::Hub;
use crate::ai::link::{self, Roots};
use crate::pages::ai::{AiEffect, AiView, LinkState};
use crate::pages::{Models, Want, Wants};
use crate::storage::DataDir;
use crate::theme::ai::NOTICE_EXPIRY_MS;

/// Wakes the thread of the panel.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

pub struct AiPart {
    hub: Rc<RefCell<Hub>>,
    links: Links,
    view: AiView,
    /// The page that shows the links is on screen.
    watched: bool,
}

impl AiPart {
    /// `records` is the data folder of the app and `exe` the program the
    /// tools are told to start.
    pub fn new(
        hub: Rc<RefCell<Hub>>,
        roots: Roots,
        records: DataDir,
        exe: PathBuf,
        wake: Wake,
    ) -> Self {
        // One small file, read here so that it is known before the page
        // was ever shown.
        let linked = Tool::ALL
            .into_iter()
            .any(|tool| link::is_linked(tool, &records));
        let links = Links::new(roots, records, exe, wake);
        let view = AiView {
            linked,
            tools: links::unknown(),
            ..AiView::default()
        };
        Self {
            hub,
            links,
            view,
            watched: false,
        }
    }

    /// Takes in what the worker and the hub have to tell. Returns whether
    /// the panel has to be drawn again.
    pub fn heard(&mut self, now_ms: u64) -> bool {
        let mut changed = false;
        for Told { tools, said } in self.links.told() {
            changed = true;
            self.view.linked = tools
                .iter()
                .any(|tool| matches!(tool.state, Some(LinkState::On { .. })));
            self.view.tools = tools;
            self.view.said = said.or(self.view.said);
        }
        self.refresh(now_ms) | changed
    }

    /// Reads the hub anew. True when something other than the passing of
    /// time is different.
    fn refresh(&mut self, now_ms: u64) -> bool {
        let Ok(mut hub) = self.hub.try_borrow_mut() else {
            return false;
        };
        hub.tick(now_ms);
        let sessions = hub.sessions(now_ms);
        let questions = hub.questions(now_ms);
        let notices = hub.notices(now_ms);
        let old = &self.view;
        let same_sessions = old.sessions.len() == sessions.len()
            && old.sessions.iter().zip(&sessions).all(|(a, b)| {
                (a.id, a.state, &a.message, &a.project) == (b.id, b.state, &b.message, &b.project)
            });
        let same_questions = old
            .questions
            .iter()
            .map(|q| q.id)
            .eq(questions.iter().map(|q| q.id));
        let same_notices = old
            .notices
            .iter()
            .map(|n| n.id)
            .eq(notices.iter().map(|n| n.id));
        self.view.at_ms = now_ms;
        self.view.sessions = sessions;
        self.view.questions = questions;
        self.view.notices = notices;
        !(same_sessions && same_questions && same_notices)
    }

    /// Looks up the links when the page comes on screen.
    pub fn follow(&mut self, wants: Wants, now_ms: u64) -> bool {
        let watched = wants.has(Want::AiTools);
        let came = watched && !self.watched;
        self.watched = watched;
        if !came {
            return false;
        }
        // What was said about an earlier change is old news by now.
        self.view.said = None;
        self.ask(Job::Look);
        self.refresh(now_ms);
        true
    }

    /// Does what the user picked. An answer the hub no longer takes, for a
    /// question that ended meanwhile, is dropped: that is no answer.
    pub fn carry_out(&mut self, effect: AiEffect, now_ms: u64) {
        match effect {
            AiEffect::Answer { question, option } => {
                if let Ok(mut hub) = self.hub.try_borrow_mut() {
                    // Refused means the question is over.
                    let _ = hub.answer(question, option, now_ms);
                }
            }
            AiEffect::DismissQuestion(question) => {
                if let Ok(mut hub) = self.hub.try_borrow_mut() {
                    hub.dismiss_question(question, now_ms);
                }
            }
            AiEffect::DismissNotice(notice) => {
                if let Ok(mut hub) = self.hub.try_borrow_mut() {
                    hub.dismiss_notice(notice, now_ms);
                }
            }
            AiEffect::Link(tool) => {
                self.view.said = None;
                self.ask(Job::Link(tool));
            }
            AiEffect::Unlink(tool) => {
                self.view.said = None;
                self.ask(Job::Unlink(tool));
            }
        }
        self.refresh(now_ms);
    }

    pub fn lend<'a>(&'a self, models: &mut Models<'a>) {
        models.ai = Some(&self.view);
    }

    /// How things stand, for the settings window.
    pub fn view(&self) -> &AiView {
        &self.view
    }

    /// Looks up the links again, for a window that shows them.
    pub fn look(&mut self) {
        self.ask(Job::Look);
    }

    fn ask(&mut self, job: Job) {
        let gone = self.links.ask(job, &mut self.view.tools);
        self.view.said = gone.or(self.view.said);
    }

    /// When the first question or notice runs out.
    pub fn due(&self) -> Option<u64> {
        let at = self.view.at_ms;
        let questions = self.view.questions.iter().map(|q| q.remaining_ms);
        let notices = self
            .view
            .notices
            .iter()
            .map(|n| NOTICE_EXPIRY_MS.saturating_sub(n.age_ms));
        questions.chain(notices).min().map(|left| at + left.max(1))
    }
}
