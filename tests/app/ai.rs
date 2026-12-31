//! The AI tools, from the pipe to the page and back.

use notch::ai::Tool;
use notch::ai::hub::Outcome;
use notch::ipc::{Request, Response};
use notch::pages::ai::answer_id;
use notch::settings::pages::Page;
use notch::ui::Id;

use crate::requests::tool;
use crate::support::{App, on_a_hidden_desktop};

const PAGE: Id = Id::new("ai");
const MINUTE_MS: u64 = 60_000;

impl App {
    pub fn put_a_question(&self) -> u64 {
        let asked = self.call(Request::Ask {
            client: tool(),
            question: "Go on?".to_owned(),
            options: vec!["Yes".to_owned(), "No".to_owned()],
            timeout_ms: MINUTE_MS,
        });
        match asked {
            Ok(Response::Asked { question }) => question,
            other => panic!("not asked: {other:?}"),
        }
    }

    /// Whether nobody has answered it, and its time is not up.
    pub fn is_pending(&self, question: u64) -> bool {
        self.outcome(question) == Outcome::Pending
    }

    fn outcome(&self, question: u64) -> Outcome {
        let answer = self.call(Request::Outcome {
            client: tool(),
            question,
        });
        match answer {
            Ok(Response::Outcome(outcome)) => outcome,
            other => panic!("no outcome: {other:?}"),
        }
    }
}

#[test]
fn a_question_is_answered_by_a_press_on_it() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("ai-answer");
        let question = app.put_a_question();
        app.open(Page::Ai);
        app.until(|app| app.shows(answer_id(question, 0)));
        assert_eq!(app.outcome(question), Outcome::Pending);

        app.click(answer_id(question, 0));
        let answered = Outcome::Answered {
            index: 0,
            option: "Yes".to_owned(),
        };
        assert_eq!(app.outcome(question), answered);
        app.leave();
    });
}

#[test]
fn a_question_nobody_answers_is_no_answer() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("ai-silence");
        let question = app.put_a_question();
        app.clock.advance_ms(2 * MINUTE_MS);
        assert!(matches!(app.outcome(question), Outcome::NoAnswer(_)));
        app.pass(MINUTE_MS);
        app.assert_asleep();
    });
}

#[test]
fn a_link_is_only_made_after_the_press_that_confirms_it() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("ai-link");
        let records = app.profile.data_dir().to_owned();
        // The tool is found in the test folder, which holds its own.
        std::fs::create_dir_all(records.join("roaming").join("Claude")).unwrap();
        app.open(Page::Ai);
        let switch = PAGE.child("tools").child("switch");
        let switch = switch.child(Tool::ClaudeDesktop.code());
        let linked = |app: &App| {
            app.look(|_, cx| {
                let tool = cx.models.ai.and_then(|ai| ai.tool(Tool::ClaudeDesktop));
                tool.and_then(|link| link.state)
            })
        };
        app.until(|app| linked(app).is_some() && app.shows(switch));
        let before = linked(&app);
        app.pass(2_000);
        app.click(switch);
        app.pass(2_000);
        assert_eq!(linked(&app), before, "asked first");
        app.click(PAGE.child("link"));
        app.until(|app| linked(app) != before);
        app.leave();
        app.assert_asleep();
    });
}
