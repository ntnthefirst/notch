use super::*;

#[test]
fn a_question_waits_until_the_user_answers() {
    let mut server = ready();
    let mut waiting = waiting(&mut server, 1_000);
    assert_eq!(
        waiting.poll(),
        Request::Outcome {
            client: client_of(&server),
            question: 7
        }
    );
    let pending = || Ok(Response::Outcome(Outcome::Pending));
    assert_eq!(waiting.heard(pending(), 2_000), None);
    assert_eq!(waiting.heard(pending(), 20_000), None);
    let answered = Ok(Response::Outcome(Outcome::Answered {
        index: 0,
        option: "Ja".to_owned(),
    }));
    let ended = waiting.heard(answered, 21_000).unwrap();
    assert!(!ended.withdraw);
    let reply = json::parse(&ended.reply).unwrap();
    assert_eq!(reply.get("id").and_then(Value::as_str), Some("q1"));
    assert_eq!(
        tool_text(&reply),
        ("The user chose option 1: \"Ja\".".to_owned(), false)
    );
}

#[test]
fn every_end_without_an_answer_says_no_answer_and_never_yes() {
    let mut server = ready();
    let ends: [(Result<Response, IpcError>, u64, bool); 7] = [
        (
            Ok(Response::Outcome(Outcome::NoAnswer(NoAnswer::TimedOut))),
            5_000,
            false,
        ),
        (
            Ok(Response::Outcome(Outcome::NoAnswer(NoAnswer::Dismissed))),
            5_000,
            false,
        ),
        (
            Ok(Response::Outcome(Outcome::NoAnswer(NoAnswer::Lost))),
            5_000,
            false,
        ),
        // The panel went away, or never closes the question itself.
        (Err(IpcError::NoPanel), 5_000, false),
        (Err(IpcError::Foreign), 5_000, false),
        (
            Ok(Response::Outcome(Outcome::Pending)),
            1_000 + 34 * SECOND_MS,
            true,
        ),
        (Err(IpcError::TimedOut), 1_000 + 34 * SECOND_MS, false),
    ];
    for (answer, now_ms, withdraw) in ends {
        let mut waiting = waiting(&mut server, 1_000);
        let ended = waiting.heard(answer.clone(), now_ms).unwrap();
        assert_eq!(ended.withdraw, withdraw, "{answer:?}");
        let (text, failed) = tool_text(&json::parse(&ended.reply).unwrap());
        assert!(text.starts_with("No answer: "), "{text}");
        assert!(text.ends_with(NOT_CONSENT), "{text}");
        assert!(!failed);
    }
}

#[test]
fn a_panel_that_is_busy_for_a_moment_does_not_end_the_wait() {
    let mut server = ready();
    let mut waiting = waiting(&mut server, 0);
    for _ in 0..limits::ASK_MISSES_MAX {
        assert_eq!(waiting.heard(Err(IpcError::TimedOut), 100), None);
    }
    // A word from the panel wipes the slate.
    assert_eq!(
        waiting.heard(Ok(Response::Outcome(Outcome::Pending)), 200),
        None
    );
    for _ in 0..limits::ASK_MISSES_MAX {
        assert_eq!(waiting.heard(Err(IpcError::Broken), 300), None);
    }
    let ended = waiting.heard(Err(IpcError::Broken), 400).unwrap();
    assert!(
        ended
            .reply
            .contains("No answer: Notch no longer has the question")
    );
}

#[test]
fn the_wait_ends_a_little_after_the_deadline_the_tool_asked_for() {
    let mut server = ready();
    let mut waiting = waiting(&mut server, 1_000);
    let pending = || Ok(Response::Outcome(Outcome::Pending));
    let deadline = 1_000 + 30 * SECOND_MS;
    assert_eq!(waiting.heard(pending(), deadline), None);
    assert_eq!(
        waiting.heard(pending(), deadline + limits::ASK_GRACE_MS - 1),
        None
    );
    assert!(
        waiting
            .heard(pending(), deadline + limits::ASK_GRACE_MS)
            .is_some()
    );
    assert_eq!(
        waiting.withdraw(),
        Request::Withdraw {
            client: client_of(&server),
            question: 7
        }
    );
}
