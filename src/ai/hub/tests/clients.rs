use super::*;

#[test]
fn a_hook_and_the_mcp_client_of_one_session_share_one_row() {
    let mut hub = Hub::new();
    hub.report(&hook("s", r"C:\Code\Notch", Change::Prompt), START);
    hub.set_status(
        &client("mcp-1", "c:/code/notch/"),
        State::Working,
        "Running the tests",
        START + 1,
    );
    let sessions = hub.sessions(START + 2);
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].message, "Running the tests");

    // The other order: the client is heard first, the hook later.
    let mut hub = Hub::new();
    hub.set_status(
        &client("mcp-1", r"C:\code\notch"),
        State::Working,
        "Reading",
        START,
    );
    hub.report(
        &hook("s", r"C:\code\notch", Change::State(State::Done)),
        START + 1,
    );
    assert_eq!(states(&hub, START + 2), [("notch".to_owned(), State::Done)]);
}

#[test]
fn each_client_claims_at_most_one_session_in_its_folder() {
    let mut hub = Hub::new();
    let cwd = r"C:\code\notch";
    hub.report(&hook("s1", cwd, Change::Prompt), START);
    hub.report(&hook("s2", cwd, Change::Prompt), START + 1);
    hub.set_status(&client("mcp-1", cwd), State::Working, "one", START + 2);
    hub.set_status(&client("mcp-2", cwd), State::Working, "two", START + 3);
    hub.set_status(&client("mcp-3", cwd), State::Working, "three", START + 4);
    let mut messages: Vec<String> = hub
        .sessions(START + 5)
        .into_iter()
        .map(|s| s.message)
        .collect();
    messages.sort();
    assert_eq!(messages, ["one", "three", "two"]);
}

#[test]
fn sessions_of_different_tools_in_one_folder_are_not_merged() {
    let mut hub = Hub::new();
    let cwd = r"C:\code\notch";
    hub.report(&hook("s", cwd, Change::Prompt), START);
    let codex = Client {
        id: "mcp-9".to_owned(),
        tool: Some(Tool::Codex),
        cwd: cwd.to_owned(),
    };
    hub.set_status(&codex, State::Working, "Codex here", START + 1);
    let tools: Vec<Option<Tool>> = hub
        .sessions(START + 2)
        .into_iter()
        .map(|s| s.tool)
        .collect();
    assert_eq!(tools, [Some(Tool::ClaudeCode), Some(Tool::Codex)]);
}

#[test]
fn a_client_without_a_folder_gets_its_own_row() {
    let mut hub = Hub::new();
    let desktop = |id: &str| Client {
        id: id.to_owned(),
        tool: Some(Tool::ClaudeDesktop),
        cwd: String::new(),
    };
    hub.set_status(&desktop("mcp-1"), State::Working, "one", START);
    hub.set_status(&desktop("mcp-2"), State::Done, "two", START + 1);
    assert_eq!(hub.sessions(START + 2).len(), 2);
    assert_eq!(hub.sessions(START + 2)[0].project, "");
}

#[test]
fn a_client_without_a_folder_joins_the_only_session_it_can_be() {
    let mut hub = Hub::new();
    hub.report(&hook("s1", r"C:\code\notch", Change::Prompt), START);
    let quiet = client("http-1", "");
    hub.set_status(&quiet, State::Working, "Reading", START + 1);
    assert_eq!(
        states(&hub, START + 1),
        [("notch".to_owned(), State::Working)]
    );
    // What it asks and says carries the project of that session.
    let options = ["Ja".to_owned(), "Nee".to_owned()];
    hub.ask(&quiet, "Doorgaan?", &options, 60_000, START + 2)
        .unwrap();
    assert_eq!(hub.questions(START + 2)[0].project, "notch");
    hub.notify(&quiet, "Klaar", "", START + 2).unwrap();
    assert_eq!(hub.notices(START + 2)[0].project, "notch");

    // The other way round: the hook is heard after the client.
    let mut hub = Hub::new();
    hub.set_status(&quiet, State::Working, "Reading", START);
    hub.report(&hook("s1", r"C:\code\notch", Change::Prompt), START + 1);
    assert_eq!(
        states(&hub, START + 1),
        [("notch".to_owned(), State::Working)]
    );
}

#[test]
fn a_client_without_a_folder_is_not_put_under_a_guessed_project() {
    let mut hub = Hub::new();
    hub.report(&hook("s1", r"C:\code\a", Change::Prompt), START);
    hub.report(&hook("s2", r"C:\code\b", Change::Prompt), START);
    hub.set_status(&client("http-1", ""), State::Working, "?", START + 1);
    assert_eq!(hub.sessions(START + 1).len(), 3);
}

#[test]
fn a_client_that_is_gone_takes_its_session_along() {
    let mut hub = Hub::new();
    hub.set_status(&client("mcp-1", r"C:\code\a"), State::Working, "a", START);
    hub.set_status(&client("mcp-2", r"C:\code\b"), State::Working, "b", START);
    hub.client_gone("mcp-1", START + 1);
    assert_eq!(states(&hub, START + 1), [("b".to_owned(), State::Working)]);
}

#[test]
fn notices_are_short_newest_first_and_go_away() {
    let mut hub = Hub::new();
    let sender = client("mcp-1", r"C:\code\notch");
    let first = hub.notify(&sender, "Build klaar", "", START).unwrap();
    let second = hub
        .notify(
            &sender,
            &"t".repeat(500),
            "regel 1\nregel 2",
            START + SECOND_MS,
        )
        .unwrap();
    assert_ne!(first, second);
    assert_eq!(hub.notify(&sender, " \n ", "body only", START), None);

    let notices = hub.notices(START + 2 * SECOND_MS);
    assert_eq!(notices.len(), 2);
    assert_eq!(notices[0].id, second);
    assert_eq!(
        notices[0].title.chars().count(),
        limits::NOTICE_TITLE_MAX_CHARS
    );
    assert_eq!(notices[0].body, "regel 1 regel 2");
    assert_eq!(notices[0].age_ms, SECOND_MS);
    assert_eq!(notices[1].title, "Build klaar");
    assert_eq!(notices[1].project, "notch");

    assert!(
        hub.notices(START + SECOND_MS + limits::NOTICE_EXPIRY_MS)
            .is_empty()
    );
}

#[test]
fn the_number_of_notices_is_bounded() {
    let mut hub = Hub::new();
    let sender = client("mcp-1", "");
    for number in 0..limits::NOTICES_MAX + 4 {
        hub.notify(&sender, &format!("notice {number}"), "", START);
    }
    let notices = hub.notices(START);
    assert_eq!(notices.len(), limits::NOTICES_MAX);
    assert_eq!(notices.last().map(|n| n.title.as_str()), Some("notice 4"));
}
