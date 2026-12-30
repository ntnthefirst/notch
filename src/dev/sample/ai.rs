//! AI sessions: what the tools report about their work, the questions
//! they put to the user and the notices they send.

mod work;

use super::{Content, Moment, State, cast};
use crate::ai::Tool;
use crate::ai::hub::{Change, Client, Hub, NoticeView, QuestionView, SessionReport, SessionView};
use crate::ai::link::{LinkError, Linked};
use crate::strings::Lang;

/// Waiting is one tool that has stopped to ask something. Failing is a
/// tool that could not be linked because it is not installed.
pub const STATES: &[State] = &State::ALL;

const MS_PER_SECOND: u64 = 1_000;
/// How long ago a question was put, and how long the tool waits for the
/// answer, both in seconds.
const ASKED_AGO: u64 = 40;
const ANSWER_WITHIN: u64 = 600;
/// A notice leaves the page after ten minutes, so none is older than
/// this many minutes.
const NOTICE_AGO_MAX: u64 = 8;

pub struct Sample {
    pub hub: Hub,
    /// Every tool, and how it is linked when it is.
    pub links: Vec<(Tool, Option<Linked>)>,
    /// The sentence about a tool that could not be linked.
    pub problem: Option<&'static str>,
    lang: Lang,
}

impl Sample {
    pub fn now_ms(&self) -> u64 {
        Moment::unix_ms()
    }

    pub fn sessions(&self) -> Vec<SessionView> {
        self.hub.sessions(self.now_ms())
    }

    pub fn questions(&self) -> Vec<QuestionView> {
        self.hub.questions(self.now_ms())
    }

    pub fn notices(&self) -> Vec<NoticeView> {
        self.hub.notices(self.now_ms())
    }

    /// One tool at work in a folder below the code of the viewer. A tool
    /// that waits has put its question.
    fn work(&mut self, number: usize, work: &work::Work, lang: Lang) -> Option<()> {
        let cwd = format!(r"{}\code\{}", cast::HOME, work.folder);
        let session = format!("sample-session-{number}");
        let report = |change: Change, message: Option<&str>| SessionReport {
            tool: Some(work.tool),
            session: session.clone(),
            cwd: cwd.clone(),
            change,
            message: message.map(str::to_owned),
        };
        let started = Moment::minutes_ago(work.minutes_ago);
        self.hub.report(&report(Change::Opened, None), started);
        let message = work.message.get(lang);
        self.hub
            .report(&report(Change::State(work.stage), Some(message)), started);
        let client = Client {
            id: format!("sample-client-{number}"),
            tool: Some(work.tool),
            cwd,
        };
        if let Some(question) = &work.question {
            let options: Vec<String> = question
                .options
                .iter()
                .map(|option| option.get(lang).to_owned())
                .collect();
            let asked = Moment::seconds_ago(ASKED_AGO);
            let timeout = ANSWER_WITHIN * MS_PER_SECOND;
            self.hub
                .ask(&client, question.text.get(lang), &options, timeout, asked)
                .ok()?;
        }
        if let Some((title, body)) = &work.notice {
            let sent = Moment::minutes_ago(work.minutes_ago.min(NOTICE_AGO_MAX));
            let (title, body) = (title.get(lang), body.get(lang));
            self.hub.notify(&client, title, body, sent)?;
        }
        Some(())
    }
}

impl Content for Sample {
    fn texts(&self) -> Vec<String> {
        let sessions = self.sessions().into_iter();
        let mut texts: Vec<String> = sessions
            .flat_map(|session| [session.project, session.message])
            .collect();
        for question in self.questions() {
            texts.push(question.text);
            texts.extend(question.options);
        }
        texts.extend(
            self.notices()
                .into_iter()
                .flat_map(|notice| [notice.title, notice.body]),
        );
        let linked = self.links.iter().filter_map(|(_, linked)| *linked);
        let said = linked
            .map(|linked| linked.text().get(self.lang))
            .chain(self.problem);
        texts.extend(said.map(str::to_owned));
        texts
    }
}

pub fn sample(state: State, lang: Lang) -> Option<Sample> {
    let linked = matches!(state, State::Full | State::Waiting | State::Busy);
    let link = |tool: Tool| match tool {
        Tool::ClaudeCode if linked => Some(Linked::Full),
        Tool::Codex if linked => Some(Linked::WithoutHooks),
        Tool::ClaudeCode | Tool::Codex | Tool::ClaudeDesktop => None,
    };
    let mut sample = Sample {
        hub: Hub::new(),
        links: Tool::ALL.iter().map(|tool| (*tool, link(*tool))).collect(),
        problem: (state == State::Failing).then(|| LinkError::Missing.text().get(lang)),
        lang,
    };
    let work: Vec<work::Work> = match state {
        State::Full => work::today().into_iter().collect(),
        State::Waiting => work::today()
            .into_iter()
            .filter(|work| work.question.is_some())
            .collect(),
        State::Busy => work::everything(),
        State::Empty | State::Failing => Vec::new(),
    };
    for (work, number) in work.iter().zip(1..) {
        sample.work(number, work, lang)?;
    }
    Some(sample)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::hub::State as Stage;
    use crate::theme::ai::{MESSAGE_MAX_CHARS, OPTIONS_MAX};

    #[test]
    fn three_tools_work_wait_and_finish() {
        for lang in Lang::ALL {
            let sample = sample(State::Full, lang).unwrap();
            let sessions = sample.sessions();
            let stages: Vec<Stage> = sessions.iter().map(|session| session.state).collect();
            assert_eq!(stages[0], Stage::Waiting, "the one that waits comes first");
            assert!(stages.contains(&Stage::Working) && stages.contains(&Stage::Done));
            assert_eq!(sessions.len(), 3);
            assert!(
                sessions
                    .iter()
                    .all(|session| !session.project.contains('\\'))
            );
            let questions = sample.questions();
            assert_eq!(questions.len(), 1);
            assert_eq!(questions[0].options.len(), 3);
            assert!(questions[0].remaining_ms > 0);
            assert_eq!(questions[0].project, sessions[0].project);
            assert_eq!(sample.notices().len(), 1);
            assert!(sample.links.iter().any(|(_, linked)| linked.is_none()));
            assert!(sample.problem.is_none());
        }
    }

    #[test]
    fn a_busy_day_fills_the_page_with_long_messages() {
        for lang in Lang::ALL {
            let sample = sample(State::Busy, lang).unwrap();
            let sessions = sample.sessions();
            assert_eq!(sessions.len(), 12);
            let longest = sessions
                .iter()
                .map(|session| session.message.chars().count())
                .max();
            assert!(longest.unwrap() > MESSAGE_MAX_CHARS * 3 / 4);
            let questions = sample.questions();
            assert_eq!(questions.len(), 4);
            assert!(
                questions
                    .iter()
                    .any(|question| question.options.len() == OPTIONS_MAX)
            );
            assert!(sample.notices().len() >= 4);
        }
    }

    #[test]
    fn the_other_states_show_what_they_are_named_for() {
        let waiting = sample(State::Waiting, Lang::Nl).unwrap();
        assert_eq!(waiting.sessions().len(), 1);
        assert_eq!(waiting.questions().len(), 1);
        let empty = sample(State::Empty, Lang::Nl).unwrap();
        assert!(
            empty.sessions().is_empty() && empty.links.iter().all(|(_, linked)| linked.is_none())
        );
        for lang in Lang::ALL {
            let failing = sample(State::Failing, lang).unwrap();
            assert_eq!(failing.problem, Some(LinkError::Missing.text().get(lang)));
            assert!(failing.sessions().is_empty());
        }
    }
}
