//! The whole way of a question and of a link, with fake settings below a
//! test folder: what is picked on the page, what the hub and the files
//! hold afterwards, and the frame that shows it.

mod address;

use std::path::Path;
use std::time::{Duration, Instant};

use super::*;
use crate::ai::Tool;
use crate::ai::hub::{Client, NoAnswer, Outcome};
use crate::dev::offscreen::Offscreen;
use crate::ipc::IpcError;
use crate::pages::ai::{LinkState, answer_id, switch_id};
use crate::pages::scenes::bench::Bench;
use crate::pages::scenes::world::World;
use crate::pages::{Effect, PageId};
use crate::storage::testing::TestDir;
use crate::strings::{Lang, Text};

const ORIGINAL: &str = "{\n    \"theme\": \"dark\",\n    \"mcpServers\": {}\n}\n";

fn part(dir: &TestDir, hub: &Rc<RefCell<Hub>>) -> AiPart {
    AiPart::new(
        Rc::clone(hub),
        Setup {
            roots: Roots::below(dir.path()),
            records: dir.data_dir(),
            exe: dir.path().join("notch.exe"),
            gate: Gate {
                panel: Arc::new(|_| Err(IpcError::NoPanel)),
                first_port: 0,
            },
        },
        Arc::new(|| {}),
    )
}

fn client() -> Client {
    Client {
        id: "one".to_owned(),
        tool: Some(Tool::ClaudeCode),
        cwd: r"C:\work\site".to_owned(),
    }
}

fn ask(hub: &Rc<RefCell<Hub>>, text: &str, now_ms: u64) -> u64 {
    let options = ["Ja".to_owned(), "Nee".to_owned()];
    hub.borrow_mut()
        .ask(&client(), text, &options, 60_000, now_ms)
        .unwrap()
}

fn outcome(hub: &Rc<RefCell<Hub>>, question: u64, now_ms: u64) -> Outcome {
    hub.borrow_mut().outcome("one", question, now_ms)
}

/// Waits for the thread that works on the files.
fn settled(part: &mut AiPart, now_ms: u64) {
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        part.heard(now_ms);
        let done = part.view.tools.iter().all(|t| !t.busy && t.state.is_some());
        if done {
            return;
        }
        assert!(Instant::now() < until, "the links thread did not answer");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// One frame of the page with what the part lends.
fn frame(bench: &mut Bench<'_>, part: &AiPart) {
    bench.world.ai = Some(part.view.clone());
    bench.settle();
}

/// A click on the page, carried out by the part.
fn click(bench: &mut Bench<'_>, part: &mut AiPart, id: crate::ui::Id) {
    let now = bench.world.now_ms();
    for effect in bench.click(id) {
        if let Effect::Ai(effect) = effect {
            part.carry_out(effect, now);
        }
    }
}

#[test]
fn only_a_picked_answer_reaches_the_tool() {
    let dir = TestDir::new("ai-answer");
    let offscreen = Offscreen::new().unwrap();
    let hub = Rc::new(RefCell::new(Hub::new()));
    let mut bench = Bench::open(&offscreen, World::quiet(Lang::Nl), PageId::Ai);
    let mut part = part(&dir, &hub);
    let now = bench.world.now_ms();
    let question = ask(&hub, "Mag ik dit verwijderen?", now);
    assert!(part.heard(now));
    frame(&mut bench, &part);
    assert_eq!(outcome(&hub, question, now), Outcome::Pending);

    click(&mut bench, &mut part, answer_id(question, 1));
    let expected = Outcome::Answered {
        index: 1,
        option: "Nee".to_owned(),
    };
    assert_eq!(outcome(&hub, question, now), expected);
}

#[test]
fn a_lost_tool_and_a_timeout_are_no_answer() {
    let dir = TestDir::new("ai-lost");
    let offscreen = Offscreen::new().unwrap();
    let hub = Rc::new(RefCell::new(Hub::new()));
    let mut bench = Bench::open(&offscreen, World::quiet(Lang::Nl), PageId::Ai);
    let mut part = part(&dir, &hub);
    let now = bench.world.now_ms();

    let lost = ask(&hub, "Eerste", now);
    part.heard(now);
    frame(&mut bench, &part);
    hub.borrow_mut().client_gone("one", now);
    // The frame still shows the question: the hub no longer takes it.
    click(&mut bench, &mut part, answer_id(lost, 0));
    assert_eq!(
        outcome(&hub, lost, now),
        Outcome::NoAnswer(NoAnswer::Withdrawn)
    );
    assert!(part.view.questions.is_empty());

    let late = ask(&hub, "Tweede", now);
    part.heard(now);
    assert_eq!(part.due(), Some(now + 60_000));
    part.heard(now + 60_000);
    assert!(part.view.questions.is_empty());
    part.carry_out(
        AiEffect::Answer {
            question: late,
            option: 0,
        },
        now + 60_000,
    );
    assert_eq!(
        outcome(&hub, late, now + 60_000),
        Outcome::NoAnswer(NoAnswer::TimedOut)
    );
}

#[test]
fn text_from_a_tool_arrives_harmless() {
    let dir = TestDir::new("ai-hostile");
    let hub = Rc::new(RefCell::new(Hub::new()));
    let mut part = part(&dir, &hub);
    ask(
        &hub,
        "Ja\u{202e}\u{7}\neen\u{200b} https://example.test",
        1_000,
    );
    part.heard(1_000);
    let text = &part.view.questions[0].text;
    assert_eq!(text, "Ja een https://example.test");
}

fn read(path: &Path) -> Vec<u8> {
    std::fs::read(path).unwrap()
}

#[test]
fn a_switch_links_and_unlinks_and_leaves_the_file_as_it_was() {
    let dir = TestDir::new("ai-link");
    let offscreen = Offscreen::new().unwrap();
    let hub = Rc::new(RefCell::new(Hub::new()));
    let folder = dir.path().join("roaming").join("Claude");
    std::fs::create_dir_all(&folder).unwrap();
    let settings = folder.join("claude_desktop_config.json");
    std::fs::write(&settings, ORIGINAL).unwrap();

    let mut bench = Bench::open(&offscreen, World::quiet(Lang::Nl), PageId::Ai);
    let mut part = part(&dir, &hub);
    let now = bench.world.now_ms();
    let wants = bench.wants();
    assert!(part.follow(wants, now));
    settled(&mut part, now);
    let desktop = |part: &AiPart| part.view.tool(Tool::ClaudeDesktop).unwrap().clone();
    assert_eq!(desktop(&part).state, Some(LinkState::Off));
    assert!(
        desktop(&part).changes[0]
            .file
            .starts_with(dir.path().to_str().unwrap())
    );
    frame(&mut bench, &part);

    click(&mut bench, &mut part, switch_id(Tool::ClaudeDesktop));
    assert_eq!(read(&settings), ORIGINAL.as_bytes());
    bench.settle();
    click(&mut bench, &mut part, crate::pages::ai::LINK);
    settled(&mut part, now);
    assert_eq!(desktop(&part).state, Some(LinkState::On { hooks: true }));
    assert_eq!(part.view.said, Some(Text::AiLinked));
    assert_ne!(read(&settings), ORIGINAL.as_bytes());
    frame(&mut bench, &part);

    click(&mut bench, &mut part, switch_id(Tool::ClaudeDesktop));
    settled(&mut part, now);
    assert_eq!(desktop(&part).state, Some(LinkState::Off));
    assert_eq!(read(&settings), ORIGINAL.as_bytes());
}

#[test]
fn a_link_that_cannot_be_made_says_so_and_stays_usable() {
    let dir = TestDir::new("ai-gone");
    let hub = Rc::new(RefCell::new(Hub::new()));
    let mut part = part(&dir, &hub);
    part.look();
    settled(&mut part, 0);
    part.links.end();

    part.carry_out(AiEffect::Link(Tool::ClaudeDesktop), 0);

    assert_eq!(part.view.said, Some(Text::AiLinksGone));
    assert!(part.view.tools.iter().all(|tool| !tool.busy));
}

#[test]
fn a_question_while_the_page_is_off_is_answered_as_not_available() {
    let dir = TestDir::new("ai-page-off");
    let hub = Rc::new(RefCell::new(Hub::new()));
    let mut part = part(&dir, &hub);
    let open = ask(&hub, "Doorgaan?", 0);
    part.set_page(false, 10);
    assert!(part.view.questions.is_empty());
    let none = Outcome::NoAnswer(NoAnswer::Off);
    assert_eq!(outcome(&hub, open, 20), none);
    let asked = ask(&hub, "Nog een?", 30);
    assert_eq!(outcome(&hub, asked, 40), none);
}
