use super::*;

fn options() -> Vec<String> {
    vec!["Ja".to_owned(), "Nee".to_owned()]
}

fn kinds(batch: &Batch) -> Vec<EventKind> {
    batch
        .events
        .iter()
        .map(|event| event.kind.clone())
        .collect()
}

fn action(widget: &str, name: &str) -> EventKind {
    EventKind::Action {
        widget: widget.to_owned(),
        action: name.to_owned(),
    }
}

#[test]
fn an_answer_reaches_the_client_that_asked_and_nobody_else() {
    let mut hub = Hub::new();
    let asker = client("mcp-1", "");
    let other = client("mcp-2", "");
    hub.seen(&other, START);
    let id = hub
        .ask(&asker, "Doorgaan?", &options(), MINUTE_MS, START)
        .unwrap();
    hub.answer(id, 0, START + 2 * SECOND_MS).unwrap();

    let batch = hub.read_events(&asker, 10, START + 5 * SECOND_MS);
    assert_eq!(batch.missed, 0);
    assert_eq!(
        kinds(&batch),
        [EventKind::Answered {
            question: id,
            index: 0,
            option: "Ja".to_owned()
        }]
    );
    assert_eq!(batch.events[0].age_ms, 3 * SECOND_MS);
    assert!(
        hub.read_events(&other, 10, START + 5 * SECOND_MS)
            .events
            .is_empty()
    );
}

#[test]
fn an_event_is_handed_out_once() {
    let mut hub = Hub::new();
    let reader = client("mcp-1", "");
    hub.seen(&reader, START);
    hub.widget_action("ci", "rerun", START + 1);
    assert_eq!(hub.read_events(&reader, 10, START + 2).events.len(), 1);
    assert!(hub.read_events(&reader, 10, START + 3).events.is_empty());
}

#[test]
fn questions_that_end_without_an_answer_say_why() {
    let mut hub = Hub::new();
    let asker = client("mcp-1", "");
    let timed_out = hub
        .ask(&asker, "Een?", &options(), MINUTE_MS, START)
        .unwrap();
    let dismissed = hub
        .ask(&asker, "Twee?", &options(), 5 * MINUTE_MS, START)
        .unwrap();
    let withdrawn = hub
        .ask(&asker, "Drie?", &options(), 5 * MINUTE_MS, START)
        .unwrap();
    hub.dismiss_question(dismissed, START + SECOND_MS);
    hub.withdraw("mcp-1", withdrawn, START + SECOND_MS);
    hub.tick(START + MINUTE_MS);

    let batch = hub.read_events(&asker, 10, START + MINUTE_MS);
    assert_eq!(
        kinds(&batch),
        [
            EventKind::Unanswered {
                question: dismissed,
                reason: NoAnswer::Dismissed
            },
            EventKind::Unanswered {
                question: timed_out,
                reason: NoAnswer::TimedOut
            },
        ]
    );
}

#[test]
fn a_timeout_is_told_once_however_often_time_passes() {
    let mut hub = Hub::new();
    let asker = client("mcp-1", "");
    hub.ask(&asker, "Een?", &options(), MINUTE_MS, START)
        .unwrap();
    for step in 0..5 {
        hub.tick(START + MINUTE_MS + step);
    }
    assert_eq!(
        hub.read_events(&asker, 10, START + 2 * MINUTE_MS)
            .events
            .len(),
        1
    );
}

#[test]
fn widget_actions_reach_every_client() {
    let mut hub = Hub::new();
    let (one, two) = (client("mcp-1", ""), client("mcp-2", ""));
    hub.seen(&one, START);
    hub.seen(&two, START);
    assert!(hub.widget_action("ci", "rerun", START + 1));
    for reader in [&one, &two] {
        assert_eq!(
            kinds(&hub.read_events(reader, 10, START + 2)),
            [action("ci", "rerun")]
        );
    }
}

#[test]
fn widget_actions_with_odd_names_are_refused() {
    let mut hub = Hub::new();
    let reader = client("mcp-1", "");
    hub.seen(&reader, START);
    for (widget, name) in [
        ("", "go"),
        ("ci", ""),
        ("CI", "go"),
        ("ci", "rm -rf"),
        ("a/b", "go"),
    ] {
        assert!(
            !hub.widget_action(widget, name, START + 1),
            "{widget} {name}"
        );
    }
    assert!(hub.read_events(&reader, 10, START + 2).events.is_empty());
}

#[test]
fn a_closed_notice_is_told_to_the_client_that_sent_it() {
    let mut hub = Hub::new();
    let sender = client("mcp-1", "");
    let other = client("mcp-2", "");
    hub.seen(&other, START);
    let notice = hub.notify(&sender, "Klaar", "", START).unwrap();
    assert!(hub.dismiss_notice(notice, START + 1));
    assert!(!hub.dismiss_notice(notice, START + 2));
    assert!(hub.notices(START + 2).is_empty());
    assert_eq!(
        kinds(&hub.read_events(&sender, 10, START + 3)),
        [EventKind::Dismissed { notice }]
    );
    assert!(hub.read_events(&other, 10, START + 3).events.is_empty());
}

#[test]
fn a_client_hears_nothing_from_before_its_first_contact() {
    let mut hub = Hub::new();
    hub.widget_action("ci", "old", START);
    let late = client("mcp-late", "");
    assert!(hub.read_events(&late, 10, START + 1).events.is_empty());
    hub.widget_action("ci", "new", START + 2);
    assert_eq!(
        kinds(&hub.read_events(&late, 10, START + 3)),
        [action("ci", "new")]
    );
}

#[test]
fn a_read_gives_at_most_what_was_asked_and_the_rest_comes_next() {
    let mut hub = Hub::new();
    let reader = client("mcp-1", "");
    hub.seen(&reader, START);
    for number in 0..5 {
        hub.widget_action("w", &format!("a{number}"), START + number);
    }
    let first = hub.read_events(&reader, 2, START + 10);
    assert_eq!(kinds(&first), [action("w", "a0"), action("w", "a1")]);
    let second = hub.read_events(&reader, 2, START + 10);
    assert_eq!(kinds(&second), [action("w", "a2"), action("w", "a3")]);
    let third = hub.read_events(&reader, 2, START + 10);
    assert_eq!(kinds(&third), [action("w", "a4")]);
    assert!(first.events[0].seq < first.events[1].seq);
    assert!(first.events[1].seq < second.events[0].seq);
}

#[test]
fn a_read_never_gives_more_than_the_hard_limit() {
    let mut hub = Hub::new();
    let reader = client("mcp-1", "");
    hub.seen(&reader, START);
    for _ in 0..limits::EVENTS_PER_READ_MAX + 10 {
        hub.widget_action("w", "go", START);
    }
    let batch = hub.read_events(&reader, u32::MAX, START);
    assert_eq!(batch.events.len(), limits::EVENTS_PER_READ_MAX as usize);
    // Asking for none still gives one: a read that can never advance
    // would only fill the queue.
    assert_eq!(hub.read_events(&reader, 0, START).events.len(), 1);
}

#[test]
fn the_queue_is_bounded_and_a_slow_reader_is_told_what_it_lost() {
    let mut hub = Hub::new();
    let slow = client("mcp-slow", "");
    hub.seen(&slow, START);
    let total = limits::EVENTS_MAX as u64 + 30;
    for number in 0..total {
        hub.widget_action("w", &format!("a{number}"), START + number);
    }
    let batch = hub.read_events(&slow, 3, START + total);
    assert_eq!(batch.missed, 30);
    assert_eq!(kinds(&batch)[0], action("w", "a30"));
    // The loss is reported once.
    assert_eq!(hub.read_events(&slow, 3, START + total).missed, 0);
}

#[test]
fn events_lost_for_someone_else_are_not_counted_against_a_reader() {
    let mut hub = Hub::new();
    let asker = client("mcp-1", "");
    let bystander = client("mcp-2", "");
    hub.seen(&bystander, START);
    let id = hub
        .ask(&asker, "Een?", &options(), MINUTE_MS, START)
        .unwrap();
    hub.answer(id, 0, START + 1).unwrap();
    for _ in 0..limits::EVENTS_MAX {
        hub.widget_action("w", "go", START + 2);
    }
    // The answer fell out of the queue; so did nothing meant for mcp-2.
    assert_eq!(hub.read_events(&asker, 1, START + 3).missed, 1);
    assert_eq!(hub.read_events(&bystander, 1, START + 3).missed, 0);
}

#[test]
fn the_number_of_remembered_clients_is_bounded() {
    let mut hub = Hub::new();
    let first = client("mcp-first", "");
    hub.seen(&first, START);
    hub.widget_action("w", "early", START + 1);
    for number in 0..limits::CLIENTS_MAX as u64 {
        hub.seen(&client(&format!("mcp-{number}"), ""), START + 2 + number);
    }
    // The first client was idle longest and lost its place: to the queue
    // it is new again, so it does not get the old event.
    assert!(hub.read_events(&first, 10, START + 1_000).events.is_empty());
}

#[test]
fn a_client_that_left_and_came_back_starts_anew() {
    let mut hub = Hub::new();
    let reader = client("mcp-1", "");
    hub.seen(&reader, START);
    hub.widget_action("w", "go", START + 1);
    hub.client_gone("mcp-1", START + 2);
    assert!(hub.read_events(&reader, 10, START + 3).events.is_empty());
}

#[test]
fn a_client_with_an_unusable_id_reads_nothing() {
    let mut hub = Hub::new();
    let odd = client("has space", "");
    hub.seen(&odd, START);
    hub.widget_action("w", "go", START + 1);
    assert_eq!(hub.read_events(&odd, 10, START + 2), Batch::default());
}
