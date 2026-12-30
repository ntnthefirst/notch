use super::*;
use crate::ai::Tool;
use crate::ai::hub::{Change, Client, EventKind, NoAnswer, Outcome, SessionReport, State};
use crate::json::Object;
use crate::shelf::targets::Target;
use crate::theme::clock::SECOND_MS;

const START: u64 = 1_000_000;

/// Keeps widgets the way a real keeper would, minus the drawing. It knows
/// one kind of widget.
#[derive(Default)]
struct Shelf {
    widgets: Vec<(String, Value)>,
}

impl WidgetHost for Shelf {
    fn set(&mut self, id: &str, widget: &Value) -> Result<(), String> {
        if widget.get("type").and_then(Value::as_str) != Some("stat") {
            return Err("Unknown widget type.".to_owned());
        }
        self.widgets.retain(|(kept, _)| kept != id);
        self.widgets.push((id.to_owned(), widget.clone()));
        Ok(())
    }

    fn remove(&mut self, id: &str) -> bool {
        let before = self.widgets.len();
        self.widgets.retain(|(kept, _)| kept != id);
        self.widgets.len() < before
    }

    fn list(&self) -> Vec<String> {
        self.widgets.iter().map(|(id, _)| id.clone()).collect()
    }
}

fn client() -> Client {
    Client {
        id: "mcp-1".to_owned(),
        tool: Some(Tool::ClaudeCode),
        cwd: r"C:\code\notch".to_owned(),
    }
}

fn stat(value: &str) -> Value {
    let mut widget = Object::new();
    widget.insert("type", "stat");
    widget.insert("value", value);
    Value::Object(widget)
}

fn ask(hub: &mut Hub, shelf: &mut Shelf, now_ms: u64) -> u64 {
    let request = Request::Ask {
        client: client(),
        question: "Doorgaan?".to_owned(),
        options: vec!["Ja".to_owned(), "Nee".to_owned()],
        timeout_ms: 30 * SECOND_MS,
    };
    match handle(hub, shelf, request, now_ms) {
        Response::Asked { question } => question,
        other => panic!("unexpected {other:?}"),
    }
}

fn outcome(hub: &mut Hub, shelf: &mut Shelf, question: u64, now_ms: u64) -> Response {
    let request = Request::Outcome {
        client: client(),
        question,
    };
    handle(hub, shelf, request, now_ms)
}

#[test]
fn a_report_from_a_hook_becomes_a_session() {
    let (mut hub, mut shelf) = (Hub::new(), Shelf::default());
    let report = Request::Session(SessionReport {
        tool: Some(Tool::Codex),
        session: "t1".to_owned(),
        cwd: r"C:\code\notch".to_owned(),
        change: Change::State(State::Done),
        message: Some("Klaar".to_owned()),
    });
    assert_eq!(handle(&mut hub, &mut shelf, report, START), Response::Done);
    let sessions = hub.sessions(START);
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].state, State::Done);
    assert_eq!(sessions[0].message, "Klaar");
}

#[test]
fn a_notice_is_shown_and_one_without_a_title_is_refused() {
    let (mut hub, mut shelf) = (Hub::new(), Shelf::default());
    let notify = |title: &str| Request::Notify {
        client: client(),
        title: title.to_owned(),
        body: "Alle tests slagen".to_owned(),
    };
    let shown = handle(&mut hub, &mut shelf, notify("Build klaar"), START);
    assert!(matches!(shown, Response::Shown { .. }), "{shown:?}");
    assert_eq!(hub.notices(START).len(), 1);

    let refused = handle(&mut hub, &mut shelf, notify("  "), START);
    assert_eq!(refused, Response::Refused(NO_TITLE.to_owned()));
    assert_eq!(hub.notices(START).len(), 1);
}

#[test]
fn a_status_shows_as_the_state_of_the_session() {
    let (mut hub, mut shelf) = (Hub::new(), Shelf::default());
    let status = Request::Status {
        client: client(),
        state: State::Working,
        text: "Tests draaien".to_owned(),
    };
    assert_eq!(handle(&mut hub, &mut shelf, status, START), Response::Done);
    let sessions = hub.sessions(START);
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].state, State::Working);
    assert_eq!(sessions[0].message, "Tests draaien");
}

#[test]
fn a_question_stays_pending_until_the_user_picks() {
    let (mut hub, mut shelf) = (Hub::new(), Shelf::default());
    let question = ask(&mut hub, &mut shelf, START);
    assert_eq!(
        outcome(&mut hub, &mut shelf, question, START + SECOND_MS),
        Response::Outcome(Outcome::Pending)
    );

    hub.answer(question, 1, START + 2 * SECOND_MS).unwrap();
    assert_eq!(
        outcome(&mut hub, &mut shelf, question, START + 3 * SECOND_MS),
        Response::Outcome(Outcome::Answered {
            index: 1,
            option: "Nee".to_owned()
        })
    );
}

#[test]
fn a_question_nobody_answers_ends_as_no_answer() {
    let (mut hub, mut shelf) = (Hub::new(), Shelf::default());
    let question = ask(&mut hub, &mut shelf, START);
    assert_eq!(
        outcome(&mut hub, &mut shelf, question, START + 31 * SECOND_MS),
        Response::Outcome(Outcome::NoAnswer(NoAnswer::TimedOut))
    );
}

#[test]
fn a_question_that_breaks_the_rules_is_refused_with_the_reason() {
    let (mut hub, mut shelf) = (Hub::new(), Shelf::default());
    let request = Request::Ask {
        client: client(),
        question: "Doorgaan?".to_owned(),
        options: vec!["Ja".to_owned()],
        timeout_ms: 30 * SECOND_MS,
    };
    let Response::Refused(why) = handle(&mut hub, &mut shelf, request, START) else {
        panic!("a question with one option was taken");
    };
    assert!(why.contains("2 to 6"), "{why}");
    assert!(hub.questions(START).is_empty());
}

#[test]
fn a_withdrawn_question_is_gone_from_the_page() {
    let (mut hub, mut shelf) = (Hub::new(), Shelf::default());
    let question = ask(&mut hub, &mut shelf, START);
    let withdraw = Request::Withdraw {
        client: client(),
        question,
    };
    assert_eq!(
        handle(&mut hub, &mut shelf, withdraw, START),
        Response::Done
    );
    assert!(hub.questions(START).is_empty());
    assert_eq!(
        outcome(&mut hub, &mut shelf, question, START),
        Response::Outcome(Outcome::NoAnswer(NoAnswer::Withdrawn))
    );
}

#[test]
fn one_client_cannot_see_or_end_the_question_of_another() {
    let (mut hub, mut shelf) = (Hub::new(), Shelf::default());
    let question = ask(&mut hub, &mut shelf, START);
    let other = Client {
        id: "mcp-2".to_owned(),
        ..client()
    };
    let withdraw = Request::Withdraw {
        client: other.clone(),
        question,
    };
    handle(&mut hub, &mut shelf, withdraw, START);
    assert_eq!(hub.questions(START).len(), 1);
    let peek = Request::Outcome {
        client: other,
        question,
    };
    assert_eq!(
        handle(&mut hub, &mut shelf, peek, START),
        Response::Outcome(Outcome::NoAnswer(NoAnswer::Lost))
    );
}

#[test]
fn widgets_are_kept_listed_replaced_and_removed() {
    let (mut hub, mut shelf) = (Hub::new(), Shelf::default());
    let set = |id: &str, value: &str| Request::SetWidget {
        client: client(),
        id: id.to_owned(),
        widget: stat(value),
    };
    assert_eq!(
        handle(&mut hub, &mut shelf, set("ci", "1"), START),
        Response::Done
    );
    assert_eq!(
        handle(&mut hub, &mut shelf, set("ci", "2"), START),
        Response::Done
    );
    assert_eq!(
        handle(&mut hub, &mut shelf, set("tests", "9"), START),
        Response::Done
    );
    let list = Request::ListWidgets { client: client() };
    assert_eq!(
        handle(&mut hub, &mut shelf, list, START),
        Response::Widgets(vec!["ci".to_owned(), "tests".to_owned()])
    );
    assert_eq!(shelf.widgets[0].1, stat("2"));

    let remove = || Request::RemoveWidget {
        client: client(),
        id: "ci".to_owned(),
    };
    assert_eq!(
        handle(&mut hub, &mut shelf, remove(), START),
        Response::Done
    );
    assert_eq!(
        handle(&mut hub, &mut shelf, remove(), START),
        Response::Refused(NO_SUCH_WIDGET.to_owned())
    );
}

#[test]
fn a_widget_with_a_bad_id_or_too_much_in_it_never_reaches_the_keeper() {
    let (mut hub, mut shelf) = (Hub::new(), Shelf::default());
    for id in ["", "Has Space", "../up", "UPPER", &"a".repeat(41)] {
        let set = Request::SetWidget {
            client: client(),
            id: id.to_owned(),
            widget: stat("1"),
        };
        assert_eq!(
            handle(&mut hub, &mut shelf, set, START),
            Response::Refused(BAD_WIDGET_ID.to_owned()),
            "{id}"
        );
        let remove = Request::RemoveWidget {
            client: client(),
            id: id.to_owned(),
        };
        assert_eq!(
            handle(&mut hub, &mut shelf, remove, START),
            Response::Refused(BAD_WIDGET_ID.to_owned()),
            "{id}"
        );
    }
    let heavy = Request::SetWidget {
        client: client(),
        id: "heavy".to_owned(),
        widget: stat(&"x".repeat(limits::WIDGET_MAX_BYTES)),
    };
    assert_eq!(
        handle(&mut hub, &mut shelf, heavy, START),
        Response::Refused(WIDGET_TOO_LARGE.to_owned())
    );
    assert!(shelf.widgets.is_empty());
}

#[test]
fn what_the_keeper_refuses_is_told_to_the_tool() {
    let (mut hub, mut shelf) = (Hub::new(), Shelf::default());
    let mut script = Object::new();
    script.insert("type", "script");
    let set = Request::SetWidget {
        client: client(),
        id: "x".to_owned(),
        widget: Value::Object(script),
    };
    assert_eq!(
        handle(&mut hub, &mut shelf, set, START),
        Response::Refused("Unknown widget type.".to_owned())
    );
}

#[test]
fn a_long_list_of_widgets_is_cut_off() {
    let (mut hub, mut shelf) = (Hub::new(), Shelf::default());
    for number in 0..limits::WIDGETS_LISTED_MAX + 5 {
        shelf.widgets.push((format!("w{number}"), stat("1")));
    }
    let list = Request::ListWidgets { client: client() };
    let Response::Widgets(ids) = handle(&mut hub, &mut shelf, list, START) else {
        panic!("no list");
    };
    assert_eq!(ids.len(), limits::WIDGETS_LISTED_MAX);
}

#[test]
fn events_are_read_once_and_never_more_than_the_limit_at_a_time() {
    let (mut hub, mut shelf) = (Hub::new(), Shelf::default());
    let read = |max| Request::ReadEvents {
        client: client(),
        max,
    };
    // The first read makes the client known; it hears what comes after.
    handle(&mut hub, &mut shelf, read(1), START);
    for _ in 0..limits::EVENTS_PER_READ_MAX + 10 {
        assert!(hub.widget_action("ci", "rerun", START));
    }
    let Response::Events(first) = handle(&mut hub, &mut shelf, read(u32::MAX), START) else {
        panic!("no events");
    };
    assert_eq!(first.events.len(), limits::EVENTS_PER_READ_MAX as usize);
    assert!(matches!(first.events[0].kind, EventKind::Action { .. }));
    let Response::Events(rest) = handle(&mut hub, &mut shelf, read(u32::MAX), START) else {
        panic!("no events");
    };
    assert_eq!(rest.events.len(), 10);
}

#[test]
fn a_client_that_says_goodbye_takes_its_questions_along() {
    let (mut hub, mut shelf) = (Hub::new(), Shelf::default());
    ask(&mut hub, &mut shelf, START);
    assert_eq!(hub.sessions(START).len(), 1);
    let bye = Request::Bye { client: client() };
    assert_eq!(handle(&mut hub, &mut shelf, bye, START), Response::Done);
    assert!(hub.questions(START).is_empty());
    assert!(hub.sessions(START).is_empty());
}

#[test]
fn files_are_not_for_this_side_and_leave_no_trace_on_it() {
    let (mut hub, mut shelf) = (Hub::new(), Shelf::default());
    let files = Request::Files {
        action: Target::Keep,
        files: vec![r"C:\a.txt".to_owned()],
    };
    assert_eq!(
        handle(&mut hub, &mut shelf, files, START),
        Response::Refused(NO_FILES_HERE.to_owned())
    );
    assert!(hub.sessions(START).is_empty());
    assert!(hub.notices(START).is_empty());
}
