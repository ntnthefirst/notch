use super::*;

fn options(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|text| (*text).to_owned()).collect()
}

fn ask(hub: &mut Hub, asker: &Client, now_ms: u64) -> u64 {
    hub.ask(
        asker,
        "Mag ik de database legen?",
        &options(&["Ja", "Nee"]),
        MINUTE_MS,
        now_ms,
    )
    .unwrap()
}

#[test]
fn a_question_is_shown_with_its_options_in_the_order_given() {
    let mut hub = Hub::new();
    let asker = client("mcp-1", r"C:\code\notch");
    let id = hub
        .ask(
            &asker,
            "  Welke aanpak?\n",
            &options(&["Snel", "Grondig", "Niet doen"]),
            MINUTE_MS,
            START,
        )
        .unwrap();
    let open = hub.questions(START + 10 * SECOND_MS);
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].id, id);
    assert_eq!(open[0].tool, Some(Tool::ClaudeCode));
    assert_eq!(open[0].project, "notch");
    assert_eq!(open[0].text, "Welke aanpak?");
    assert_eq!(open[0].options, ["Snel", "Grondig", "Niet doen"]);
    assert_eq!(open[0].asked_ms, START);
    assert_eq!(open[0].remaining_ms, 50 * SECOND_MS);
}

#[test]
fn a_question_carries_nothing_that_could_favour_an_answer() {
    // The view is the whole of what the panel gets to draw a question
    // from. Taking it apart here means a new field, such as a default or a
    // recommended answer, cannot be added without changing this test.
    let mut hub = Hub::new();
    ask(&mut hub, &client("mcp-1", ""), START);
    let QuestionView {
        id: _,
        tool: _,
        project: _,
        text: _,
        options,
        asked_ms: _,
        remaining_ms: _,
    } = hub.questions(START).remove(0);
    let plain: Vec<String> = options;
    assert_eq!(plain, ["Ja", "Nee"]);
}

#[test]
fn the_answer_the_user_picks_is_the_outcome() {
    let mut hub = Hub::new();
    let asker = client("mcp-1", "");
    let id = ask(&mut hub, &asker, START);
    assert_eq!(hub.outcome("mcp-1", id, START + 1), Outcome::Pending);

    assert_eq!(hub.answer(id, 1, START + 2), Ok(()));
    let answered = Outcome::Answered {
        index: 1,
        option: "Nee".to_owned(),
    };
    assert_eq!(hub.outcome("mcp-1", id, START + 3), answered);
    assert!(hub.questions(START + 3).is_empty());
    // Asking again later gives the same outcome, not a new one.
    assert_eq!(hub.outcome("mcp-1", id, START + MINUTE_MS), answered);
}

#[test]
fn no_answer_in_time_is_no_answer_and_never_a_yes() {
    let mut hub = Hub::new();
    let id = ask(&mut hub, &client("mcp-1", ""), START);
    assert_eq!(
        hub.outcome("mcp-1", id, START + MINUTE_MS - 1),
        Outcome::Pending
    );
    let late = START + MINUTE_MS;
    assert_eq!(
        hub.outcome("mcp-1", id, late),
        Outcome::NoAnswer(NoAnswer::TimedOut)
    );
    assert!(hub.questions(late).is_empty());
}

#[test]
fn a_pick_after_the_deadline_counts_for_nothing() {
    let mut hub = Hub::new();
    let id = ask(&mut hub, &client("mcp-1", ""), START);
    let late = START + MINUTE_MS;
    assert_eq!(hub.answer(id, 0, late), Err(AnswerError::Closed));
    assert_eq!(
        hub.outcome("mcp-1", id, late + 1),
        Outcome::NoAnswer(NoAnswer::TimedOut)
    );
}

#[test]
fn an_answer_cannot_be_changed_or_given_twice() {
    let mut hub = Hub::new();
    let id = ask(&mut hub, &client("mcp-1", ""), START);
    hub.answer(id, 1, START + 1).unwrap();
    assert_eq!(hub.answer(id, 0, START + 2), Err(AnswerError::Closed));
    assert!(!hub.dismiss_question(id, START + 3));
    assert_eq!(
        hub.outcome("mcp-1", id, START + 4),
        Outcome::Answered {
            index: 1,
            option: "Nee".to_owned()
        }
    );
}

#[test]
fn a_pick_must_name_a_real_question_and_a_real_option() {
    let mut hub = Hub::new();
    let id = ask(&mut hub, &client("mcp-1", ""), START);
    assert_eq!(
        hub.answer(id + 1, 0, START),
        Err(AnswerError::UnknownQuestion)
    );
    assert_eq!(hub.answer(id, 2, START), Err(AnswerError::NoSuchOption));
    assert_eq!(
        hub.answer(id, usize::MAX, START),
        Err(AnswerError::NoSuchOption)
    );
    assert_eq!(hub.outcome("mcp-1", id, START), Outcome::Pending);
}

#[test]
fn closing_a_question_is_no_answer() {
    let mut hub = Hub::new();
    let id = ask(&mut hub, &client("mcp-1", ""), START);
    assert!(hub.dismiss_question(id, START + 1));
    assert_eq!(
        hub.outcome("mcp-1", id, START + 2),
        Outcome::NoAnswer(NoAnswer::Dismissed)
    );
    assert_eq!(hub.answer(id, 0, START + 3), Err(AnswerError::Closed));
}

#[test]
fn the_tool_that_asked_can_take_its_question_back() {
    let mut hub = Hub::new();
    let id = ask(&mut hub, &client("mcp-1", ""), START);
    // Another client cannot.
    hub.withdraw("mcp-2", id, START + 1);
    assert_eq!(hub.questions(START + 1).len(), 1);
    hub.withdraw("mcp-1", id, START + 2);
    assert!(hub.questions(START + 2).is_empty());
    assert_eq!(
        hub.outcome("mcp-1", id, START + 3),
        Outcome::NoAnswer(NoAnswer::Withdrawn)
    );
}

#[test]
fn a_question_is_lost_to_anyone_but_the_client_that_asked() {
    let mut hub = Hub::new();
    let id = ask(&mut hub, &client("mcp-1", ""), START);
    hub.answer(id, 0, START + 1).unwrap();
    assert_eq!(
        hub.outcome("mcp-2", id, START + 2),
        Outcome::NoAnswer(NoAnswer::Lost)
    );
    assert_eq!(
        hub.outcome("mcp-1", 9_999, START + 2),
        Outcome::NoAnswer(NoAnswer::Lost)
    );
}

#[test]
fn an_ended_question_is_remembered_for_a_while_and_then_forgotten() {
    let mut hub = Hub::new();
    let id = ask(&mut hub, &client("mcp-1", ""), START);
    hub.answer(id, 0, START).unwrap();
    let kept = START + limits::QUESTION_KEEP_MS - 1;
    assert!(matches!(
        hub.outcome("mcp-1", id, kept),
        Outcome::Answered { .. }
    ));
    assert_eq!(
        hub.outcome("mcp-1", id, START + limits::QUESTION_KEEP_MS),
        Outcome::NoAnswer(NoAnswer::Lost)
    );
}

#[test]
fn questions_that_cannot_be_answered_fairly_are_refused() {
    let mut hub = Hub::new();
    let asker = client("mcp-1", "");
    let mut refuse = |question: &str, texts: &[&str]| {
        hub.ask(&asker, question, &options(texts), MINUTE_MS, START)
            .unwrap_err()
    };
    assert_eq!(refuse(" \n", &["Ja", "Nee"]), AskError::NoQuestion);
    assert_eq!(refuse("Vraag?", &[]), AskError::OptionCount);
    assert_eq!(refuse("Vraag?", &["Ja"]), AskError::OptionCount);
    assert_eq!(
        refuse("Vraag?", &["1", "2", "3", "4", "5", "6", "7"]),
        AskError::OptionCount
    );
    assert_eq!(refuse("Vraag?", &["Ja", "  "]), AskError::BlankOption);
    assert_eq!(
        refuse("Vraag?", &["Ja", " ja\n"]),
        AskError::SameOptionTwice
    );
    assert!(hub.questions(START).is_empty());

    let nobody = Client {
        id: "not an id".to_owned(),
        tool: None,
        cwd: String::new(),
    };
    assert_eq!(
        hub.ask(
            &nobody,
            "Vraag?",
            &options(&["Ja", "Nee"]),
            MINUTE_MS,
            START
        ),
        Err(AskError::BadClient)
    );
}

#[test]
fn every_refusal_has_a_sentence() {
    for error in [
        AskError::NoQuestion,
        AskError::OptionCount,
        AskError::BlankOption,
        AskError::SameOptionTwice,
        AskError::TooManyOpen,
        AskError::BadClient,
    ] {
        assert!(error.sentence().ends_with('.'));
    }
}

#[test]
fn long_questions_and_options_are_cut_to_fit() {
    let mut hub = Hub::new();
    let long_options = options(&[&"a".repeat(500), &"b".repeat(500)]);
    hub.ask(
        &client("mcp-1", ""),
        &"q".repeat(5_000),
        &long_options,
        MINUTE_MS,
        START,
    )
    .unwrap();
    let open = hub.questions(START);
    assert_eq!(open[0].text.chars().count(), limits::QUESTION_MAX_CHARS);
    for option in &open[0].options {
        assert_eq!(option.chars().count(), limits::OPTION_MAX_CHARS);
    }
}

#[test]
fn the_time_to_answer_is_kept_within_bounds() {
    let mut hub = Hub::new();
    let asker = client("mcp-1", "");
    hub.ask(&asker, "Kort?", &options(&["Ja", "Nee"]), 0, START)
        .unwrap();
    hub.ask(&asker, "Lang?", &options(&["Ja", "Nee"]), u64::MAX, START)
        .unwrap();
    let open = hub.questions(START);
    assert_eq!(open[0].remaining_ms, limits::QUESTION_TIMEOUT_MIN_MS);
    assert_eq!(open[1].remaining_ms, limits::QUESTION_TIMEOUT_MAX_MS);
}

#[test]
fn only_so_many_questions_are_open_at_once() {
    let mut hub = Hub::new();
    let asker = client("mcp-1", "");
    for _ in 0..limits::QUESTIONS_OPEN_MAX {
        ask(&mut hub, &asker, START);
    }
    let refused = hub.ask(
        &asker,
        "Nog een?",
        &options(&["Ja", "Nee"]),
        MINUTE_MS,
        START,
    );
    assert_eq!(refused, Err(AskError::TooManyOpen));
    // Once one has ended there is room again.
    let first = hub.questions(START)[0].id;
    hub.dismiss_question(first, START + 1);
    assert!(
        hub.ask(
            &asker,
            "Nog een?",
            &options(&["Ja", "Nee"]),
            MINUTE_MS,
            START + 2
        )
        .is_ok()
    );
}

#[test]
fn an_open_question_makes_its_session_wait_for_the_user() {
    let mut hub = Hub::new();
    let asker = client("mcp-1", r"C:\code\notch");
    hub.report(&hook("s", r"C:\code\notch", Change::Prompt), START);
    hub.report(
        &hook("z", r"C:\code\zeta", Change::State(State::Waiting)),
        START,
    );
    let id = ask(&mut hub, &asker, START + 10 * SECOND_MS);

    let sessions = hub.sessions(START + 15 * SECOND_MS);
    assert_eq!(sessions.len(), 2);
    assert_eq!(sessions[1].project, "notch");
    assert_eq!(sessions[1].state, State::Waiting);
    assert_eq!(sessions[1].message, "Mag ik de database legen?");
    assert_eq!(sessions[1].elapsed_ms, 5 * SECOND_MS);

    hub.answer(id, 0, START + 20 * SECOND_MS).unwrap();
    let after = hub.sessions(START + 21 * SECOND_MS);
    assert_eq!(after[1].project, "notch");
    assert_eq!(after[1].state, State::Working);
    assert_eq!(after[1].elapsed_ms, 21 * SECOND_MS);
}

#[test]
fn a_question_from_a_tool_without_a_session_still_shows_a_row() {
    let mut hub = Hub::new();
    let id = ask(&mut hub, &client("mcp-1", r"C:\code\notch"), START);
    assert_eq!(
        states(&hub, START + 1),
        [("notch".to_owned(), State::Waiting)]
    );
    hub.dismiss_question(id, START + 2);
    assert!(hub.sessions(START + 3).is_empty());
}

#[test]
fn a_client_that_is_gone_leaves_no_open_question_behind() {
    let mut hub = Hub::new();
    let id = ask(&mut hub, &client("mcp-1", ""), START);
    ask(&mut hub, &client("mcp-2", ""), START);
    hub.client_gone("mcp-1", START + 1);
    let open = hub.questions(START + 1);
    assert_eq!(open.len(), 1);
    assert_ne!(open[0].id, id);
    assert_eq!(hub.answer(id, 0, START + 2), Err(AnswerError::Closed));
}

#[test]
fn with_the_page_off_open_and_new_questions_end_without_an_answer() {
    let mut hub = Hub::new();
    let options = ["Ja".to_owned(), "Nee".to_owned()];
    let client = client("one", "");
    let open = hub.ask(&client, "Mag dit?", &options, 60_000, 0).unwrap();
    hub.set_off(true, 10);
    let none = Outcome::NoAnswer(NoAnswer::Off);
    assert_eq!(hub.outcome("one", open, 20), none);
    let asked = hub.ask(&client, "En dit?", &options, 60_000, 30).unwrap();
    assert_eq!(hub.outcome("one", asked, 40), none);
    assert!(hub.questions(40).is_empty());
    // A late press counts for nothing.
    assert!(hub.answer(asked, 0, 50).is_err());
    for n in 0..100 {
        hub.ask(&client, "Weer?", &options, 60_000, 60 + n).unwrap();
    }
    hub.set_off(false, 200);
    let after = hub.ask(&client, "Nu?", &options, 60_000, 210).unwrap();
    assert_eq!(hub.outcome("one", after, 220), Outcome::Pending);
}
