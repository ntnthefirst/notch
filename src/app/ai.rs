//! The AI tools, for every page that shows them. It reads what they do
//! and ask out of the hub the pipe writes into, carries out what the user
//! picked, and links and unlinks on a thread of its own.
//!
//! # What the run loop calls, and when
//!
//! 1. [`AiPart::new`] once, on the thread of the panel, with the hub that
//!    [`Requests::serve`](crate::app::requests::Requests::serve) answers
//!    from and a [`Setup`]: the two ports for AI tools of
//!    [`Ports`](crate::ports::Ports) and the path of the program. `wake`
//!    posts a message to that thread; on it the run loop calls
//!    [`AiPart::heard`] and draws when it is true.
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
//! The address that tools can talk to belongs to the same thread as the
//! links: whether it is there follows from them.
//!
//! Dropping the part waits for a change of a link that is being made.

mod endpoint;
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
use crate::ai::connection::Share;
use crate::ai::hub::Hub;
use crate::ai::link::{self, Roots};
use crate::mcp::http::{Gate, Key};
use crate::pages::ai::{AiEffect, AiView, LinkState};
use crate::pages::{Copied, Models, Want, Wants};
use crate::storage::DataDir;
use crate::theme::ai::NOTICE_EXPIRY_MS;

/// Wakes the thread of the panel.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// Where things are for the AI tools.
pub struct Setup {
    /// Where the tools keep their settings.
    pub roots: Roots,
    /// The data folder of the app.
    pub records: DataDir,
    /// The program the tools are told to start.
    pub exe: PathBuf,
    pub gate: Gate,
}

pub struct AiPart {
    hub: Rc<RefCell<Hub>>,
    links: Links,
    view: AiView,
    /// The key to the address, kept out of what the pages see.
    key: Option<Key>,
    /// The page that shows the links is on screen.
    watched: bool,
}

impl AiPart {
    pub fn new(hub: Rc<RefCell<Hub>>, setup: Setup, wake: Wake) -> Self {
        // One small file, read here so that it is known before the page
        // was ever shown.
        let linked = Tool::ALL
            .into_iter()
            .any(|tool| link::is_linked(tool, &setup.records));
        let links = Links::new(setup, wake);
        let view = AiView {
            linked,
            tools: links::unknown(),
            ..AiView::default()
        };
        Self {
            hub,
            links,
            view,
            key: None,
            watched: false,
        }
    }

    /// Takes in what the worker and the hub have to tell. Returns whether
    /// the panel has to be drawn again.
    pub fn heard(&mut self, now_ms: u64) -> bool {
        let mut changed = false;
        for told in self.links.told() {
            let Told {
                tools,
                connection,
                key,
                said,
            } = told;
            changed = true;
            self.view.connection = Some(connection);
            self.key = key;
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

    /// Whether the AI page is switched on. While it is off, questions are
    /// answered at once as not available: nobody would see them.
    pub fn set_page(&mut self, on: bool, now_ms: u64) -> bool {
        if let Ok(mut hub) = self.hub.try_borrow_mut() {
            hub.set_off(!on, now_ms);
        }
        self.refresh(now_ms)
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
            AiEffect::Link(tool) => self.change(Job::Link(tool)),
            AiEffect::Unlink(tool) => self.change(Job::Unlink(tool)),
            AiEffect::Relink(tool) => self.change(Job::Relink(tool)),
            AiEffect::Connect(on) => self.change(Job::Connect(on)),
            AiEffect::NewKey => self.change(Job::NewKey),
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

    /// The connection in a form for another tool, while it is there.
    pub fn share(&self, form: Share) -> Option<Copied> {
        let url = self.view.connection.as_ref()?.url.as_deref()?;
        let text = form.text(url, self.key.as_ref()?);
        Some(if form.has_key() {
            Copied::secret(text)
        } else {
            text.into()
        })
    }

    fn change(&mut self, job: Job) {
        // What was said about the last change is old news now.
        self.view.said = None;
        self.ask(job);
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
