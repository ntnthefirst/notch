//! Questions an AI tool puts to the user.
//!
//! A question is a line of text and a few answers to pick from. Nothing
//! here can mark one answer as the default, the recommended or the safe
//! one: the answers are a plain list and every one of them weighs the same.
//!
//! A question ends in exactly one way. Either the user picked an answer, or
//! there is no answer, and then it says so. No answer never stands for yes.

use super::Client;
use super::sessions::Pending;
use crate::ai::{Tool, text};
use crate::theme::ai as limits;

/// Why a question ended without an answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoAnswer {
    /// The time the tool gave the user ran out.
    TimedOut,
    /// The user closed the question without picking an answer.
    Dismissed,
    /// The tool that asked took the question back, or is gone.
    Withdrawn,
    /// The panel does not know the question, for instance after a restart.
    Lost,
    /// The user switched the page off that questions are asked on.
    Off,
}

impl NoAnswer {
    pub const ALL: [Self; 5] = [
        Self::TimedOut,
        Self::Dismissed,
        Self::Withdrawn,
        Self::Lost,
        Self::Off,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::TimedOut => "timeout",
            Self::Dismissed => "dismissed",
            Self::Withdrawn => "withdrawn",
            Self::Lost => "lost",
            Self::Off => "off",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|reason| reason.code() == code)
    }
}

/// Where a question stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Still open: the user can answer.
    Pending,
    /// The user picked this answer.
    Answered { index: usize, option: String },
    /// There is no answer and there will not be one.
    NoAnswer(NoAnswer),
}

/// Why a question was not put to the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AskError {
    NoQuestion,
    OptionCount,
    BlankOption,
    SameOptionTwice,
    TooManyOpen,
    BadClient,
}

impl AskError {
    /// A sentence for the tool that asked. Tools read English.
    pub const fn sentence(self) -> &'static str {
        match self {
            Self::NoQuestion => "The question is empty.",
            Self::OptionCount => "A question needs 2 to 6 options.",
            Self::BlankOption => "An option is empty.",
            Self::SameOptionTwice => "Two options are the same.",
            Self::TooManyOpen => "Too many questions are open. Wait for an answer first.",
            Self::BadClient => "The client id is not valid.",
        }
    }
}

/// Why the user's pick could not be taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnswerError {
    UnknownQuestion,
    /// The question already ended; a late pick counts for nothing.
    Closed,
    NoSuchOption,
}

/// An open question as the panel shows it. The options are in the order
/// the tool gave them and are to be drawn alike.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuestionView {
    pub id: u64,
    pub tool: Option<Tool>,
    pub project: String,
    pub text: String,
    pub options: Vec<String>,
    pub asked_ms: u64,
    pub remaining_ms: u64,
}

/// A question that just ended, for whoever has to hear about it.
pub(super) struct Ended {
    pub client: String,
    pub question: u64,
    pub outcome: Outcome,
}

#[derive(Clone, Debug)]
struct Question {
    id: u64,
    client: String,
    tool: Option<Tool>,
    project: String,
    text: String,
    options: Vec<String>,
    asked_ms: u64,
    deadline_ms: u64,
    /// How it ended and when; nothing while it is open.
    end: Option<(Outcome, u64)>,
}

impl Question {
    fn is_open(&self, now_ms: u64) -> bool {
        self.end.is_none() && now_ms < self.deadline_ms
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct Questions {
    list: Vec<Question>,
    last_id: u64,
}

impl Questions {
    pub(super) fn ask(
        &mut self,
        client: &Client,
        question: &str,
        options: &[String],
        timeout_ms: u64,
        now_ms: u64,
    ) -> Result<u64, AskError> {
        let client_id = text::id(&client.id).ok_or(AskError::BadClient)?;
        let text = text::clip(question, limits::QUESTION_MAX_CHARS);
        if text.is_empty() {
            return Err(AskError::NoQuestion);
        }
        let options = checked_options(options)?;
        let open = self.list.iter().filter(|q| q.is_open(now_ms)).count();
        if open >= limits::QUESTIONS_OPEN_MAX {
            return Err(AskError::TooManyOpen);
        }
        let patience = timeout_ms.clamp(
            limits::QUESTION_TIMEOUT_MIN_MS,
            limits::QUESTION_TIMEOUT_MAX_MS,
        );
        self.last_id += 1;
        self.list.push(Question {
            id: self.last_id,
            client: client_id.to_owned(),
            tool: client.tool,
            project: text::project_name(&client.cwd),
            text,
            options,
            asked_ms: now_ms,
            deadline_ms: now_ms.saturating_add(patience),
            end: None,
        });
        Ok(self.last_id)
    }

    /// Lets time pass: questions past their deadline end without an
    /// answer, and questions that ended long ago are forgotten. Gives back
    /// the ones that ended just now.
    pub(super) fn settle(&mut self, now_ms: u64) -> Vec<Ended> {
        let mut ended = Vec::new();
        for question in &mut self.list {
            if question.end.is_none() && now_ms >= question.deadline_ms {
                let outcome = Outcome::NoAnswer(NoAnswer::TimedOut);
                question.end = Some((outcome.clone(), question.deadline_ms));
                ended.push(Ended {
                    client: question.client.clone(),
                    question: question.id,
                    outcome,
                });
            }
        }
        self.list.retain(|question| match question.end {
            Some((_, ended_ms)) => now_ms < ended_ms.saturating_add(limits::QUESTION_KEEP_MS),
            None => true,
        });
        ended
    }

    /// The user picked the answer at `index`.
    pub(super) fn answer(
        &mut self,
        id: u64,
        index: usize,
        now_ms: u64,
    ) -> Result<Ended, AnswerError> {
        let question = self
            .list
            .iter_mut()
            .find(|question| question.id == id)
            .ok_or(AnswerError::UnknownQuestion)?;
        if !question.is_open(now_ms) {
            return Err(AnswerError::Closed);
        }
        let option = question
            .options
            .get(index)
            .ok_or(AnswerError::NoSuchOption)?;
        let outcome = Outcome::Answered {
            index,
            option: option.clone(),
        };
        question.end = Some((outcome.clone(), now_ms));
        Ok(Ended {
            client: question.client.clone(),
            question: id,
            outcome,
        })
    }

    /// Ends an open question without an answer. `asker` limits this to a
    /// question of that client. Gives nothing when there was nothing open.
    pub(super) fn close(
        &mut self,
        id: u64,
        asker: Option<&str>,
        reason: NoAnswer,
        now_ms: u64,
    ) -> Option<Ended> {
        let question = self.list.iter_mut().find(|question| {
            question.id == id && asker.is_none_or(|asker| question.client == asker)
        })?;
        if !question.is_open(now_ms) {
            return None;
        }
        let outcome = Outcome::NoAnswer(reason);
        question.end = Some((outcome.clone(), now_ms));
        Some(Ended {
            client: question.client.clone(),
            question: id,
            outcome,
        })
    }

    /// Ends every open question, for the same reason.
    pub(super) fn close_all(&mut self, reason: NoAnswer, now_ms: u64) -> Vec<Ended> {
        let open = self.list.iter().filter(|q| q.is_open(now_ms));
        let ids: Vec<u64> = open.map(|q| q.id).collect();
        ids.into_iter()
            .filter_map(|id| self.close(id, None, reason, now_ms))
            .collect()
    }

    /// Forgets the oldest ended questions beyond `most`. Where nobody has
    /// to press, a tool can ask as fast as it likes.
    pub(super) fn keep_at_most(&mut self, most: usize) {
        while self.list.len() > most {
            let Some(at) = self.list.iter().position(|q| q.end.is_some()) else {
                return;
            };
            self.list.remove(at);
        }
    }

    /// The client is gone: nobody is left to hear an answer.
    pub(super) fn close_all_of(&mut self, client_id: &str, now_ms: u64) {
        for question in &mut self.list {
            if question.client == client_id && question.is_open(now_ms) {
                question.end = Some((Outcome::NoAnswer(NoAnswer::Withdrawn), now_ms));
            }
        }
    }

    /// Where the question stands, for the client that asked it. A question
    /// that is not known, or not this client's, is lost to it.
    pub(super) fn outcome(&self, client_id: &str, id: u64, now_ms: u64) -> Outcome {
        let found = self
            .list
            .iter()
            .find(|question| question.id == id && question.client == client_id);
        match found {
            None => Outcome::NoAnswer(NoAnswer::Lost),
            Some(question) => match &question.end {
                Some((outcome, _)) => outcome.clone(),
                None if now_ms >= question.deadline_ms => Outcome::NoAnswer(NoAnswer::TimedOut),
                None => Outcome::Pending,
            },
        }
    }

    /// The open questions, oldest first.
    pub(super) fn open(&self, now_ms: u64) -> Vec<QuestionView> {
        self.list
            .iter()
            .filter(|question| question.is_open(now_ms))
            .map(|question| QuestionView {
                id: question.id,
                tool: question.tool,
                project: question.project.clone(),
                text: question.text.clone(),
                options: question.options.clone(),
                asked_ms: question.asked_ms,
                remaining_ms: question.deadline_ms.saturating_sub(now_ms),
            })
            .collect()
    }

    /// The question this client has waited on longest, if it has one open.
    pub(super) fn pending_of(&self, client_id: &str, now_ms: u64) -> Option<Pending> {
        self.list
            .iter()
            .find(|question| question.client == client_id && question.is_open(now_ms))
            .map(|question| Pending {
                asked_ms: question.asked_ms,
                text: question.text.clone(),
            })
    }
}

/// The options as they will be shown: cleaned, none empty, none twice.
fn checked_options(options: &[String]) -> Result<Vec<String>, AskError> {
    if !(limits::OPTIONS_MIN..=limits::OPTIONS_MAX).contains(&options.len()) {
        return Err(AskError::OptionCount);
    }
    let mut cleaned: Vec<String> = Vec::with_capacity(options.len());
    for option in options {
        let option = text::clip(option, limits::OPTION_MAX_CHARS);
        if option.is_empty() {
            return Err(AskError::BlankOption);
        }
        // Two buttons that read the same cannot be told apart.
        let twice = cleaned
            .iter()
            .any(|earlier| earlier.to_lowercase() == option.to_lowercase());
        if twice {
            return Err(AskError::SameOptionTwice);
        }
        cleaned.push(option);
    }
    Ok(cleaned)
}
