//! What the AI page is lent: what the tools do and ask, and how each is
//! linked. The app keeps it; the page only reads it.

use std::fmt;

use crate::ai::Tool;
use crate::ai::hub::{NoticeView, QuestionView, SessionView};
use crate::ai::link::Route;
use crate::strings::Text;

/// Everything the page shows. The times in the views are as they were at
/// `at_ms`; the page counts on from there.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct AiView {
    pub at_ms: u64,
    pub sessions: Vec<SessionView>,
    /// The open questions, oldest first.
    pub questions: Vec<QuestionView>,
    pub notices: Vec<NoticeView>,
    pub tools: Vec<ToolLink>,
    /// How the last change of a link went.
    pub said: Option<Text>,
    /// Nothing until it has been looked up.
    pub connection: Option<Connected>,
    /// A tool is linked, which is known before the tools are looked up.
    pub linked: bool,
}

impl AiView {
    /// How long `question` can still be answered at `now_ms`.
    pub fn remaining_ms(&self, question: &QuestionView, now_ms: u64) -> u64 {
        let gone = now_ms.saturating_sub(self.at_ms);
        question.remaining_ms.saturating_sub(gone)
    }

    /// The questions that are still open at `now_ms`, oldest first.
    pub fn open(&self, now_ms: u64) -> impl Iterator<Item = &QuestionView> {
        let open = move |question: &&QuestionView| self.remaining_ms(question, now_ms) > 0;
        self.questions.iter().filter(open)
    }

    /// The open question with this number.
    pub fn question(&self, id: u64, now_ms: u64) -> Option<&QuestionView> {
        self.open(now_ms).find(|question| question.id == id)
    }

    pub fn tool(&self, tool: Tool) -> Option<&ToolLink> {
        self.tools.iter().find(|link| link.tool == tool)
    }
}

/// Counts only: the words are a tool's and may hold anything.
impl fmt::Debug for AiView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AiView")
            .field("sessions", &self.sessions.len())
            .field("questions", &self.questions.len())
            .field("notices", &self.notices.len())
            .finish_non_exhaustive()
    }
}

/// How the address that tools can talk to stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Connected {
    pub on: bool,
    /// Nothing when it is off, and when no port was free.
    pub url: Option<String>,
}

/// How one tool stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolLink {
    pub tool: Tool,
    /// Nothing while it has not been looked up.
    pub state: Option<LinkState>,
    /// What the link tells the tool to do, when there is one.
    pub route: Option<Route>,
    /// A change is being made.
    pub busy: bool,
    /// What linking would add, file by file.
    pub changes: Vec<Change>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkState {
    /// The tool is not on this PC.
    NotFound,
    Off,
    /// Linked; `hooks` is false when it could not report its sessions.
    On {
        hooks: bool,
    },
}

/// What linking would add to one file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub file: String,
    pub what: Text,
}
