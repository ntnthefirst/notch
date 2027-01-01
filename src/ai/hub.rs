//! The state behind the AI page: sessions, open questions, notices, and
//! the events that tools read back.
//!
//! Pure: no clock, no window, no pipe. The caller passes the time in, as
//! milliseconds, and calls [`Hub::tick`] when time has passed. Everything
//! lives in memory and has a fixed upper size.

mod events;
mod notices;
mod questions;
mod sessions;

pub use events::{Batch, Event, EventKind};
pub use notices::NoticeView;
pub use questions::{AnswerError, AskError, NoAnswer, Outcome, QuestionView};
pub use sessions::{Change, SessionReport, SessionView, State};

use super::Tool;
use crate::theme::ai as limits;

/// A tool process that talks to the panel through the MCP server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Client {
    /// Made up by the MCP server process; unique while it runs.
    pub id: String,
    pub tool: Option<Tool>,
    /// The folder the tool works in; empty when unknown.
    pub cwd: String,
}

#[derive(Clone, Debug, Default)]
pub struct Hub {
    sessions: sessions::Sessions,
    questions: questions::Questions,
    notices: notices::Notices,
    events: events::Events,
    /// The page that shows questions is switched off.
    off: bool,
}

impl Hub {
    pub fn new() -> Self {
        Self::default()
    }

    /// Lets time pass: questions past their deadline end without an
    /// answer, and whatever is stale goes away.
    pub fn tick(&mut self, now_ms: u64) {
        for ended in self.questions.settle(now_ms) {
            self.tell(&ended, now_ms);
        }
        self.sessions.expire(now_ms);
        self.notices.expire(now_ms);
    }

    /// Whether questions can reach the user. While they cannot, every one
    /// of them ends at once without an answer, which is never consent: the
    /// open ones now, and new ones as they are asked.
    pub fn set_off(&mut self, off: bool, now_ms: u64) {
        self.tick(now_ms);
        self.off = off;
        if off {
            for ended in self.questions.close_all(NoAnswer::Off, now_ms) {
                self.tell(&ended, now_ms);
            }
        }
    }

    /// A hook reports where a session stands.
    pub fn report(&mut self, report: &SessionReport, now_ms: u64) {
        self.tick(now_ms);
        self.sessions.report(report, now_ms);
    }

    /// A tool sets the status of its own session.
    pub fn set_status(&mut self, client: &Client, state: State, text: &str, now_ms: u64) {
        self.tick(now_ms);
        self.seen(client, now_ms);
        self.sessions.status(client, state, text, now_ms);
    }

    /// The sessions to show. Those that wait for the user come first.
    pub fn sessions(&self, now_ms: u64) -> Vec<SessionView> {
        self.sessions
            .views(now_ms, |client| self.questions.pending_of(client, now_ms))
    }

    /// Puts a question to the user and gives back its number. `timeout_ms`
    /// is brought within the allowed range.
    pub fn ask(
        &mut self,
        client: &Client,
        question: &str,
        options: &[String],
        timeout_ms: u64,
        now_ms: u64,
    ) -> Result<u64, AskError> {
        self.tick(now_ms);
        let known = self.with_folder(client);
        let id = self
            .questions
            .ask(&known, question, options, timeout_ms, now_ms)?;
        self.seen(client, now_ms);
        self.sessions.touch(client, now_ms);
        if self.off {
            if let Some(ended) = self.questions.close(id, None, NoAnswer::Off, now_ms) {
                self.tell(&ended, now_ms);
            }
            self.questions.keep_at_most(limits::QUESTIONS_ENDED_MAX);
        }
        Ok(id)
    }

    /// The client with the folder of its session, when it does not name
    /// one itself.
    fn with_folder(&self, client: &Client) -> Client {
        let mut client = client.clone();
        if client.cwd.is_empty()
            && let Some(folder) = self.sessions.folder_of(&client.id)
        {
            folder.clone_into(&mut client.cwd);
        }
        client
    }

    /// The open questions, oldest first.
    pub fn questions(&self, now_ms: u64) -> Vec<QuestionView> {
        self.questions.open(now_ms)
    }

    /// The user picked the answer at `index`. A pick for a question that
    /// has already ended is refused and changes nothing.
    pub fn answer(&mut self, question: u64, index: usize, now_ms: u64) -> Result<(), AnswerError> {
        self.tick(now_ms);
        let ended = self.questions.answer(question, index, now_ms)?;
        self.tell(&ended, now_ms);
        Ok(())
    }

    /// The user closed a question without answering. That is no answer.
    pub fn dismiss_question(&mut self, question: u64, now_ms: u64) -> bool {
        self.tick(now_ms);
        let ended = self
            .questions
            .close(question, None, NoAnswer::Dismissed, now_ms);
        if let Some(ended) = &ended {
            self.tell(ended, now_ms);
        }
        ended.is_some()
    }

    /// The tool that asked takes its question back.
    pub fn withdraw(&mut self, client_id: &str, question: u64, now_ms: u64) {
        self.tick(now_ms);
        // The tool knows what it did; there is nothing to tell it.
        self.questions
            .close(question, Some(client_id), NoAnswer::Withdrawn, now_ms);
    }

    /// Where a question stands, for the client that asked it.
    pub fn outcome(&mut self, client_id: &str, question: u64, now_ms: u64) -> Outcome {
        self.tick(now_ms);
        self.questions.outcome(client_id, question, now_ms)
    }

    /// Keeps a notice from a tool. Gives nothing when it had no title.
    pub fn notify(&mut self, client: &Client, title: &str, body: &str, now_ms: u64) -> Option<u64> {
        self.tick(now_ms);
        self.seen(client, now_ms);
        let client = self.with_folder(client);
        self.notices.add(&client, title, body, now_ms)
    }

    /// The notices that still count, newest first.
    pub fn notices(&self, now_ms: u64) -> Vec<NoticeView> {
        self.notices.views(now_ms)
    }

    /// The user closed a notice.
    pub fn dismiss_notice(&mut self, notice: u64, now_ms: u64) -> bool {
        self.tick(now_ms);
        let Some(client) = self.notices.dismiss(notice) else {
            return false;
        };
        self.events
            .push(Some(&client), EventKind::Dismissed { notice }, now_ms);
        true
    }

    /// The user pressed a widget button that reports an action. Names that
    /// are not plain names are refused.
    pub fn widget_action(&mut self, widget: &str, action: &str, now_ms: u64) -> bool {
        let (Some(widget), Some(action)) = (super::text::name(widget), super::text::name(action))
        else {
            return false;
        };
        let kind = EventKind::Action {
            widget: widget.to_owned(),
            action: action.to_owned(),
        };
        // Widgets outlive the session that made them, so every tool hears.
        self.events.push(None, kind, now_ms);
        true
    }

    /// The next events for this client, oldest first.
    pub fn read_events(&mut self, client: &Client, max: u32, now_ms: u64) -> Batch {
        self.tick(now_ms);
        match super::text::id(&client.id) {
            Some(id) => self.events.read(id, max, now_ms),
            None => Batch::default(),
        }
    }

    /// Notes that a client is there, so it hears what happens from now on.
    pub fn seen(&mut self, client: &Client, now_ms: u64) {
        if let Some(id) = super::text::id(&client.id) {
            self.events.touch(id, now_ms);
        }
    }

    /// The client's process ended: its session, its open questions and its
    /// place in the event queue go with it.
    pub fn client_gone(&mut self, client_id: &str, now_ms: u64) {
        self.tick(now_ms);
        self.questions.close_all_of(client_id, now_ms);
        self.sessions.client_gone(client_id);
        self.events.forget(client_id);
    }

    /// Puts the end of a question in the event queue of the tool that
    /// asked.
    fn tell(&mut self, ended: &questions::Ended, now_ms: u64) {
        let kind = match &ended.outcome {
            Outcome::Answered { index, option } => EventKind::Answered {
                question: ended.question,
                index: *index,
                option: option.clone(),
            },
            Outcome::NoAnswer(reason) => EventKind::Unanswered {
                question: ended.question,
                reason: *reason,
            },
            Outcome::Pending => return,
        };
        self.events.push(Some(&ended.client), kind, now_ms);
    }
}

#[cfg(test)]
mod tests;
