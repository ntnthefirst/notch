//! The sources on fakes: a test folder, a server that answers from a
//! script and a computer that does not exist.

use std::sync::Mutex;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use super::*;
use crate::ai::hub::Client;
use crate::calendar::date::{Date, DateTime, Time};
use crate::net::testing::{FakeFetcher, ok, status};
use crate::storage::testing::TestDir;
use crate::system::meters::fake::FakeMeters;
use crate::theme::clock::{MINUTE_MS, SECOND_MS};

const START: u64 = 1_000_000;
/// Longer than the shipped widgets leave between two requests.
const LATER: u64 = START + 24 * 60 * MINUTE_MS;

const BUILD: &str = r#"{
  "version": 1, "id": "build", "title": "Build",
  "elements": [{ "type": "button", "label": "Again", "action": "rebuild" }]
}"#;

struct Rig {
    sources: WidgetSources,
    fetcher: FakeFetcher,
    woken: Receiver<()>,
    meters: FakeMeters,
    dir: TestDir,
}

impl Rig {
    fn new(label: &str) -> Self {
        let dir = TestDir::new(label);
        let fetcher = FakeFetcher::new(Vec::new());
        let (wake, woken) = channel();
        let wake = Mutex::new(wake);
        let sources = WidgetSources::new(
            dir.data_dir(),
            Lang::Nl,
            Arc::new(fetcher.clone()),
            Arc::new(move || {
                if let Ok(wake) = wake.lock() {
                    let _ = wake.send(());
                }
            }),
        );
        Self {
            sources,
            fetcher,
            woken,
            meters: FakeMeters::new(),
            dir,
        }
    }

    fn put(&self, id: &str, text: &str) {
        let name = format!("widgets/{id}.json");
        self.dir.data_dir().write(&name, text.as_bytes()).unwrap();
    }

    fn add(&mut self, shipped: &'static str) {
        let effect = WidgetsEffect::Add {
            shipped,
            values: Values(Vec::new()),
        };
        self.sources.apply(&effect, &mut Hub::new(), START);
    }

    fn tick(&mut self, now_ms: u64) -> Option<u64> {
        self.sources.tick(now_ms, noon(), &self.meters).1
    }

    fn answered(&mut self, now_ms: u64) {
        self.woken.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(self.sources.poll(now_ms));
    }

    fn card(&self, id: &str) -> &crate::widgets::board::Card {
        let id = WidgetId::parse(id).unwrap();
        self.sources.board().unwrap().card(&id).unwrap()
    }
}

fn noon() -> DateTime {
    Date::new(2026, 7, 14)
        .unwrap()
        .at(Time::new(12, 0, 0).unwrap())
}

const STARS: &str = r#"{"stargazers_count": 12, "forks_count": 3}"#;

#[test]
fn nothing_is_read_or_asked_until_the_widgets_are_wanted() {
    let mut rig = Rig::new("widgets-unwanted");
    rig.add("github-stars");
    assert!(rig.tick(START).is_none());
    assert!(rig.fetcher.asked().is_empty());
    assert!(!rig.sources.set_wanted(false, START));
    assert!(rig.sources.set_wanted(true, START));
    rig.fetcher.answer(ok(STARS));
    rig.tick(START);
    rig.answered(START);
    rig.sources.set_wanted(false, LATER);
    assert!(rig.tick(LATER).is_none());
    assert_eq!(rig.fetcher.asked().len(), 1);
}

#[test]
fn a_source_that_fails_keeps_what_it_had_and_says_why() {
    let mut rig = Rig::new("widgets-failing");
    rig.add("github-stars");
    rig.sources.set_wanted(true, START);
    rig.fetcher.answer(ok(STARS));
    let due = rig.tick(START);
    assert!(due.is_none(), "nothing to wait for while a request is out");
    rig.answered(START);
    let data = rig.card("github-stars").data.clone();
    assert!(data.is_some());
    let due = rig.tick(START).unwrap();
    assert!(due >= START + MINUTE_MS, "no sooner than the widget asks");

    rig.fetcher.answer(status(500));
    rig.tick(due);
    rig.answered(due);
    let card = rig.card("github-stars");
    assert_eq!(card.data, data);
    assert_eq!(card.good_ms, Some(START));
    assert!(card.trouble.as_ref().is_some_and(|why| !why.is_empty()));
    assert!(rig.tick(due).unwrap() > due, "it backs off");
}

#[test]
fn a_file_that_goes_bad_keeps_its_last_good_card() {
    let mut rig = Rig::new("widgets-bad-file");
    rig.put("build", BUILD);
    rig.put("notes", "{}");
    rig.sources.set_wanted(true, START);
    let board = rig.sources.board().unwrap();
    assert_eq!(board.cards.len(), 1);
    assert_eq!(board.broken.len(), 1);
    assert!(!board.broken[0].sentence.contains("notes.json"));

    rig.put("build", "{ not json");
    rig.sources.reload(START + SECOND_MS);
    let card = rig.card("build");
    assert!(card.trouble.is_some());
    assert_eq!(card.good_ms, Some(START));

    rig.put("build", BUILD);
    rig.sources.reload(START + 2 * SECOND_MS);
    assert!(rig.card("build").trouble.is_none());
}

#[test]
fn this_computer_is_read_again_and_again_while_wanted() {
    let mut rig = Rig::new("widgets-health");
    rig.add("system-health");
    rig.sources.set_wanted(true, START);
    let due = rig.tick(START).unwrap();
    assert!(due > START);
    assert!(rig.card("system-health").data.is_some());
    assert!(rig.tick(due).unwrap() > due);
    assert!(rig.fetcher.asked().is_empty());
}

#[test]
fn a_tick_is_saved_and_survives_reading_again() {
    let mut rig = Rig::new("widgets-tick");
    rig.add("checklist");
    rig.sources.set_wanted(true, START);
    let effect = WidgetsEffect::Tick {
        widget: WidgetId::parse("checklist").unwrap(),
        check: "water".to_owned(),
    };
    assert!(rig.sources.apply(&effect, &mut Hub::new(), START));
    assert!(rig.card("checklist").ticks.is_ticked("water"));
    rig.sources.reload(START);
    assert!(rig.card("checklist").ticks.is_ticked("water"));
}

#[test]
fn a_button_reaches_the_tools_only_while_the_widget_has_it() {
    let mut rig = Rig::new("widgets-report");
    rig.put("build", BUILD);
    rig.sources.set_wanted(true, START);
    let mut hub = Hub::new();
    let client = Client {
        id: "one".to_owned(),
        tool: None,
        cwd: String::new(),
    };
    // A client hears what happens after it first asked.
    hub.read_events(&client, 10, START);
    let report = |action: &str| WidgetsEffect::Report {
        widget: WidgetId::parse("build").unwrap(),
        action: action.to_owned(),
    };
    rig.sources.apply(&report("other"), &mut hub, START);
    assert!(hub.read_events(&client, 10, START).events.is_empty());
    rig.sources.apply(&report("rebuild"), &mut hub, START);
    assert_eq!(hub.read_events(&client, 10, START).events.len(), 1);
}

#[test]
fn adding_and_removing_never_loses_a_file() {
    let mut rig = Rig::new("widgets-aside");
    rig.put("checklist", "mine, and broken");
    rig.sources.set_wanted(true, START);
    rig.add("checklist");
    let data = rig.dir.data_dir();
    let kept = std::fs::read(data.path("widgets/checklist.json.removed-1").unwrap());
    assert_eq!(kept.unwrap(), b"mine, and broken");

    let remove = WidgetsEffect::Remove("checklist");
    rig.sources.apply(&remove, &mut Hub::new(), START);
    let board = rig.sources.board().unwrap();
    assert!(board.cards.is_empty() && board.broken.is_empty());
    assert!(board.problem.is_none());
    assert!(
        data.path("widgets/checklist.json.removed-2")
            .unwrap()
            .exists()
    );
}
