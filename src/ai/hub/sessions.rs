//! The sessions of the user's AI tools.
//!
//! A session is heard about from two sides. Hooks name it by the id the
//! tool gave it; the MCP server names it by the client process it serves.
//! Both sides report the folder the session works in, and that is how the
//! two are recognised as one session instead of shown twice.

use super::Client;
use crate::ai::{Tool, text};
use crate::theme::ai as limits;

/// What a session is doing, as the AI page shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Working,
    /// The tool cannot go on without the user.
    Waiting,
    Done,
}

impl State {
    pub const ALL: [Self; 3] = [Self::Working, Self::Waiting, Self::Done];

    pub const fn code(self) -> &'static str {
        match self {
            Self::Working => "working",
            Self::Waiting => "waiting",
            Self::Done => "done",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|state| state.code() == code)
    }
}

/// What a hook says happened to a session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// The session exists. Says nothing about what it is doing.
    Opened,
    /// The user sent a prompt: a new turn starts.
    Prompt,
    /// The session is in this state now.
    State(State),
    /// The tool sits idle at its prompt, so a turn that still counts as
    /// working has ended without saying so.
    Idle,
    /// The session is over.
    Ended,
}

/// One report from a hook.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionReport {
    pub tool: Option<Tool>,
    /// The id the tool gave the session.
    pub session: String,
    /// The folder the session works in; empty when unknown.
    pub cwd: String,
    pub change: Change,
    /// The latest thing said in the session, when the hook knows it.
    pub message: Option<String>,
}

/// A session as the AI page shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionView {
    /// Stays the same for as long as the session is known.
    pub id: u64,
    pub tool: Option<Tool>,
    pub project: String,
    pub state: State,
    pub message: String,
    /// When the session was first heard from.
    pub started_ms: u64,
    /// How long the session has been working on this turn, waiting for the
    /// user, or done.
    pub elapsed_ms: u64,
}

/// A question that keeps a client's session waiting.
pub(super) struct Pending {
    pub asked_ms: u64,
    pub text: String,
}

#[derive(Clone, Debug)]
struct Session {
    id: u64,
    tool: Option<Tool>,
    hook_id: Option<String>,
    client: Option<String>,
    cwd: String,
    /// Nothing until the session has done something worth showing.
    state: Option<State>,
    message: String,
    started_ms: u64,
    turn_ms: u64,
    since_ms: u64,
    heard_ms: u64,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Sessions {
    list: Vec<Session>,
    last_id: u64,
}

impl Sessions {
    pub(super) fn report(&mut self, report: &SessionReport, now_ms: u64) {
        let Some(hook_id) = text::id(&report.session) else {
            return;
        };
        let known = self.list.iter().position(|session| {
            session.tool == report.tool && session.hook_id.as_deref() == Some(hook_id)
        });
        if report.change == Change::Ended {
            if let Some(index) = known {
                self.list.remove(index);
            }
            return;
        }
        let index = known
            .or_else(|| self.unclaimed(report.tool, &report.cwd, |session| &session.hook_id))
            .unwrap_or_else(|| self.open(report.tool, &report.cwd, now_ms));
        let Some(session) = self.list.get_mut(index) else {
            return;
        };
        session.hook_id = Some(hook_id.to_owned());
        session.heard(&report.cwd, now_ms);
        session.apply(report.change, now_ms);
        session.say(report.message.as_deref());
    }

    /// A tool sets its own status through the MCP server.
    pub(super) fn status(&mut self, client: &Client, state: State, text: &str, now_ms: u64) {
        if let Some(session) = self.of_client(client, now_ms) {
            session.apply(Change::State(state), now_ms);
            session.say(Some(text));
        }
    }

    /// Makes sure this client has a session, so that a question it asks
    /// has a row to show on.
    pub(super) fn touch(&mut self, client: &Client, now_ms: u64) {
        self.of_client(client, now_ms);
    }

    /// The session of this client, opened or adopted when it has none yet.
    fn of_client(&mut self, client: &Client, now_ms: u64) -> Option<&mut Session> {
        let id = text::id(&client.id)?;
        let index = self
            .list
            .iter()
            .position(|session| session.client.as_deref() == Some(id))
            .or_else(|| self.unclaimed(client.tool, &client.cwd, |session| &session.client))
            .unwrap_or_else(|| self.open(client.tool, &client.cwd, now_ms));
        let session = self.list.get_mut(index)?;
        session.client = Some(id.to_owned());
        session.heard(&client.cwd, now_ms);
        Some(session)
    }

    /// The client's process is gone, and its session with it.
    pub(super) fn client_gone(&mut self, client_id: &str) {
        self.list
            .retain(|session| session.client.as_deref() != Some(client_id));
    }

    pub(super) fn expire(&mut self, now_ms: u64) {
        self.list
            .retain(|session| now_ms < session.heard_ms.saturating_add(session.patience()));
    }

    /// The sessions worth showing: those that wait for the user first,
    /// longest wait on top, then those at work, then those that are done.
    pub(super) fn views(
        &self,
        now_ms: u64,
        pending: impl Fn(&str) -> Option<Pending>,
    ) -> Vec<SessionView> {
        let mut rows: Vec<((u8, u64, u64), SessionView)> = self
            .list
            .iter()
            .filter(|session| now_ms < session.heard_ms.saturating_add(session.patience()))
            .filter_map(|session| {
                let question = session.client.as_deref().and_then(&pending);
                session.view(question, now_ms)
            })
            .collect();
        rows.sort_by_key(|(order, _)| *order);
        rows.into_iter().map(|(_, view)| view).collect()
    }

    /// A session of this tool in this folder that the other side has not
    /// claimed yet. `claim` picks the side that is asking.
    fn unclaimed(
        &self,
        tool: Option<Tool>,
        cwd: &str,
        claim: impl Fn(&Session) -> &Option<String>,
    ) -> Option<usize> {
        let free = || {
            let all = self.list.iter().enumerate();
            all.filter(|(_, session)| session.tool == tool && claim(session).is_none())
        };
        let here = free()
            .filter(|(_, session)| text::same_folder(&session.cwd, cwd))
            .max_by_key(|(_, session)| session.heard_ms);
        if let Some((index, _)) = here {
            return Some(index);
        }
        // A tool that is linked to the address does not say where it works.
        // With one session it can be, that is the one; with more, a guess
        // could put a question under the wrong project.
        tool?;
        let mut maybe = free().filter(|(_, session)| cwd.is_empty() || session.cwd.is_empty());
        match (maybe.next(), maybe.next()) {
            (Some((index, _)), None) => Some(index),
            _ => None,
        }
    }

    /// The folder this client works in, as far as its session knows.
    pub(super) fn folder_of(&self, client_id: &str) -> Option<&str> {
        self.list
            .iter()
            .find(|session| session.client.as_deref() == Some(client_id))
            .map(|session| session.cwd.as_str())
    }

    /// Adds a session and gives back its position.
    fn open(&mut self, tool: Option<Tool>, cwd: &str, now_ms: u64) -> usize {
        if self.list.len() >= limits::SESSIONS_MAX {
            let stalest = self
                .list
                .iter()
                .enumerate()
                .min_by_key(|(_, session)| session.heard_ms)
                .map(|(index, _)| index);
            if let Some(index) = stalest {
                self.list.remove(index);
            }
        }
        self.last_id += 1;
        self.list.push(Session {
            id: self.last_id,
            tool,
            hook_id: None,
            client: None,
            cwd: text::clip(cwd, limits::CWD_MAX_CHARS),
            state: None,
            message: String::new(),
            started_ms: now_ms,
            turn_ms: now_ms,
            since_ms: now_ms,
            heard_ms: now_ms,
        });
        self.list.len() - 1
    }
}

impl Session {
    fn heard(&mut self, cwd: &str, now_ms: u64) {
        self.heard_ms = now_ms;
        if self.cwd.is_empty() {
            self.cwd = text::clip(cwd, limits::CWD_MAX_CHARS);
        }
    }

    fn apply(&mut self, change: Change, now_ms: u64) {
        let next = match change {
            Change::Opened | Change::Ended => return,
            Change::Prompt => {
                self.turn_ms = now_ms;
                State::Working
            }
            Change::State(state) => state,
            Change::Idle if self.state == Some(State::Working) => State::Done,
            Change::Idle => return,
        };
        if self.state == Some(next) {
            return;
        }
        // Work that goes on after a wait is still the same turn.
        if next == State::Working && self.state != Some(State::Waiting) {
            self.turn_ms = now_ms;
        }
        self.state = Some(next);
        self.since_ms = now_ms;
    }

    fn say(&mut self, message: Option<&str>) {
        let line = text::clip(message.unwrap_or_default(), limits::MESSAGE_MAX_CHARS);
        if !line.is_empty() {
            self.message = line;
        }
    }

    /// How long the session is kept without hearing from it.
    const fn patience(&self) -> u64 {
        match self.state {
            None => limits::SESSION_OPENED_EXPIRY_MS,
            Some(State::Working) => limits::SESSION_WORKING_EXPIRY_MS,
            Some(State::Waiting) => limits::SESSION_WAITING_EXPIRY_MS,
            Some(State::Done) => limits::SESSION_DONE_EXPIRY_MS,
        }
    }

    /// The row for this session with the key it sorts by, or nothing when
    /// the session has not done anything worth showing.
    fn view(
        &self,
        question: Option<Pending>,
        now_ms: u64,
    ) -> Option<((u8, u64, u64), SessionView)> {
        let (state, since_ms, message) = match (self.state, question) {
            // Its own wait started first; the question came on top of it.
            (Some(State::Waiting), _) => (State::Waiting, self.since_ms, self.message.clone()),
            (_, Some(question)) => (State::Waiting, question.asked_ms, question.text),
            (Some(State::Working), None) => (State::Working, self.turn_ms, self.message.clone()),
            (Some(State::Done), None) => (State::Done, self.since_ms, self.message.clone()),
            (None, None) => return None,
        };
        let order = match state {
            State::Waiting => (0, since_ms, self.id),
            State::Working => (1, since_ms, self.id),
            // The one that finished last is the one the user looks for.
            State::Done => (2, u64::MAX - since_ms, self.id),
        };
        let view = SessionView {
            id: self.id,
            tool: self.tool,
            project: text::project_name(&self.cwd),
            state,
            message,
            started_ms: self.started_ms,
            elapsed_ms: now_ms.saturating_sub(since_ms),
        };
        Some((order, view))
    }
}
