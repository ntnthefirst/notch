//! Everything goes through the door a tool comes in by: a request to
//! `ai::service::handle`, with these widgets behind it.

use std::fs;

use super::*;
use crate::ai::Tool;
use crate::ai::hub::{Client, Hub};
use crate::ai::service::{NO_SUCH_WIDGET, handle};
use crate::ipc::{Request, Response};
use crate::storage::testing::TestDir;
use crate::theme::widgets::WIDGETS_MAX;
use crate::widgets::FOLDER;

const NOW: u64 = 1_000_000;

/// A panel as far as tools and widgets go, on a data folder of its own.
struct Panel {
    hub: Hub,
    widgets: ToolWidgets,
    folder: TestDir,
}

impl Panel {
    fn new(label: &str) -> Self {
        let folder = TestDir::new(label);
        Self {
            hub: Hub::new(),
            widgets: ToolWidgets::open(folder.data_dir()),
            folder,
        }
    }

    /// The same data folder after the app was started again.
    fn restarted(self) -> Self {
        Self {
            hub: Hub::new(),
            widgets: ToolWidgets::open(self.folder.data_dir()),
            folder: self.folder,
        }
    }

    fn ask(&mut self, request: Request) -> Response {
        handle(&mut self.hub, &mut self.widgets, request, NOW)
    }

    fn set(&mut self, id: &str, widget: &str) -> Response {
        let widget = json::parse(widget).unwrap();
        self.ask(Request::SetWidget {
            client: client(),
            id: id.to_owned(),
            widget,
        })
    }

    fn remove(&mut self, id: &str) -> Response {
        self.ask(Request::RemoveWidget {
            client: client(),
            id: id.to_owned(),
        })
    }

    fn listed(&mut self) -> Vec<String> {
        match self.ask(Request::ListWidgets { client: client() }) {
            Response::Widgets(ids) => ids,
            other => panic!("unexpected {other:?}"),
        }
    }

    /// The titles of the widgets the panel would draw, by id.
    fn shown(&self) -> Vec<(String, String)> {
        let listing = store::list(&self.folder.data_dir(), Lang::En);
        assert_eq!(listing.skipped, []);
        listing
            .widgets
            .iter()
            .map(|widget| {
                (
                    widget.id.as_str().to_owned(),
                    widget.title.render(None, Lang::En).text,
                )
            })
            .collect()
    }

    fn file(&self, id: &str) -> std::path::PathBuf {
        let name = format!("{FOLDER}/{id}.json");
        self.folder.data_dir().path(&name).unwrap()
    }

    /// Puts a widget file in the folder the way a person would.
    fn write_by_hand(&self, id: &str, title: &str) -> String {
        let text = widget_text(Some(id), title);
        fs::create_dir_all(self.file(id).parent().unwrap()).unwrap();
        fs::write(self.file(id), &text).unwrap();
        text
    }
}

fn client() -> Client {
    Client {
        id: "mcp-1".to_owned(),
        tool: Some(Tool::ClaudeCode),
        cwd: r"C:\code\notch".to_owned(),
    }
}

/// The smallest widget, with or without its id inside.
fn widget_text(id: Option<&str>, title: &str) -> String {
    let id = id.map_or_else(String::new, |id| format!(r#""id":"{id}","#));
    format!(r#"{{{id}"title":"{title}","elements":[{{"type":"text","text":"Hi"}}]}}"#)
}

fn refused(why: &str) -> Response {
    Response::Refused(why.to_owned())
}

fn titled(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(id, title)| ((*id).to_owned(), (*title).to_owned()))
        .collect()
}

#[test]
fn a_widget_from_a_tool_is_kept_listed_replaced_and_removed() {
    let mut panel = Panel::new("host-round");
    assert_eq!(panel.listed(), Vec::<String>::new());
    assert!(!panel.widgets.take_changed());

    assert_eq!(panel.set("ci", &widget_text(None, "Build")), Response::Done);
    assert_eq!(
        panel.set("tests", &widget_text(Some("tests"), "Tests")),
        Response::Done
    );
    assert!(panel.widgets.take_changed());
    assert!(!panel.widgets.take_changed());
    assert_eq!(panel.listed(), ["ci", "tests"]);
    assert_eq!(
        panel.shown(),
        titled(&[("ci", "Build"), ("tests", "Tests")])
    );

    assert_eq!(panel.set("ci", &widget_text(None, "Built")), Response::Done);
    assert_eq!(
        panel.shown(),
        titled(&[("ci", "Built"), ("tests", "Tests")])
    );
    assert_eq!(panel.listed(), ["ci", "tests"]);

    assert_eq!(panel.remove("ci"), Response::Done);
    assert!(panel.widgets.take_changed());
    assert_eq!(panel.remove("ci"), refused(NO_SUCH_WIDGET));
    assert!(!panel.widgets.take_changed());
    assert_eq!(panel.listed(), ["tests"]);
    assert_eq!(panel.shown(), titled(&[("tests", "Tests")]));
}

#[test]
fn the_file_of_a_widget_reads_like_one_a_person_wrote() {
    let mut panel = Panel::new("host-file");
    assert_eq!(panel.set("ci", &widget_text(None, "Build")), Response::Done);
    let text = fs::read_to_string(panel.file("ci")).unwrap();
    assert!(text.starts_with("{\n  \"id\": \"ci\",\n  \"title\": \"Build\","));
}

#[test]
fn what_the_validator_says_goes_back_to_the_tool() {
    let mut panel = Panel::new("host-refusal");
    let cases = [
        (
            r#"{"title":"Run","elements":[{"type":"script","text":"x"}]}"#,
            "elements[0].type: must be one of:",
        ),
        (
            r#"{"title":"Run","elements":[{"type":"text","text":"x"}],"onclick":"x"}"#,
            "onclick: is an unknown field",
        ),
        (
            r#"{"elements":[{"type":"text","text":"x"}]}"#,
            "title: is missing",
        ),
        (r#"["not", "a", "widget"]"#, "widget: must be an object"),
    ];
    for (widget, sentence) in cases {
        let Response::Refused(why) = panel.set("bad", widget) else {
            panic!("{widget} was taken");
        };
        assert!(why.starts_with(sentence), "{why}");
    }
    // A name the tool door lets through and that no file can have,
    // because Windows keeps it for a device.
    for device in ["nul", "con", "com1"] {
        let Response::Refused(why) = panel.set(device, &widget_text(None, "X")) else {
            panic!("{device} was taken");
        };
        assert!(why.starts_with("id: "), "{why}");
        assert_eq!(panel.remove(device), refused(NO_SUCH_WIDGET));
    }

    assert!(!panel.widgets.take_changed());
    assert_eq!(panel.listed(), Vec::<String>::new());
    assert_eq!(panel.shown(), []);
    assert!(!panel.file("bad").exists());
}

#[test]
fn the_id_inside_a_widget_has_to_be_the_id_it_is_given() {
    let mut panel = Panel::new("host-id");
    assert_eq!(
        panel.set("ci", &widget_text(Some("other"), "Build")),
        refused(ID_MISMATCH)
    );
    assert_eq!(
        panel.set("ci", r#"{"id":7,"title":"Build","elements":[]}"#),
        refused(ID_MISMATCH)
    );
    assert_eq!(panel.shown(), []);
}

#[test]
fn a_widget_the_user_wrote_is_out_of_reach_of_tools() {
    let mut panel = Panel::new("host-users");
    let by_hand = panel.write_by_hand("mine", "Mine");

    assert_eq!(panel.listed(), Vec::<String>::new());
    assert_eq!(
        panel.set("mine", &widget_text(None, "Taken")),
        refused(NOT_A_TOOLS)
    );
    assert_eq!(panel.remove("mine"), refused(NO_SUCH_WIDGET));
    assert_eq!(fs::read_to_string(panel.file("mine")).unwrap(), by_hand);
    assert!(!panel.widgets.take_changed());
    // The panel shows it all the same: it is a widget like any other.
    assert_eq!(panel.shown(), titled(&[("mine", "Mine")]));
}

#[test]
fn a_tools_widget_that_was_changed_by_hand_is_the_users_from_then_on() {
    let mut panel = Panel::new("host-edited");
    assert_eq!(panel.set("ci", &widget_text(None, "Build")), Response::Done);
    assert_eq!(
        panel.set("keep", &widget_text(None, "Keep")),
        Response::Done
    );
    let edited = panel.write_by_hand("ci", "My build");

    assert_eq!(panel.listed(), ["keep"]);
    assert_eq!(
        panel.set("ci", &widget_text(None, "Build 2")),
        refused(NOT_A_TOOLS)
    );
    assert_eq!(panel.remove("ci"), refused(NO_SUCH_WIDGET));
    assert_eq!(fs::read_to_string(panel.file("ci")).unwrap(), edited);

    // So is one the user removed and wrote anew under the same id, also
    // when the app was started again in between.
    fs::remove_file(panel.file("keep")).unwrap();
    let mut panel = panel.restarted();
    let anew = panel.write_by_hand("keep", "Kept");
    assert_eq!(panel.listed(), Vec::<String>::new());
    assert_eq!(
        panel.set("keep", &widget_text(None, "Keep 2")),
        refused(NOT_A_TOOLS)
    );
    assert_eq!(fs::read_to_string(panel.file("keep")).unwrap(), anew);
}

#[test]
fn a_widget_the_user_removed_can_be_made_again_by_a_tool() {
    let mut panel = Panel::new("host-removed");
    assert_eq!(panel.set("ci", &widget_text(None, "Build")), Response::Done);
    fs::remove_file(panel.file("ci")).unwrap();
    assert_eq!(panel.listed(), Vec::<String>::new());
    assert_eq!(panel.remove("ci"), refused(NO_SUCH_WIDGET));
    assert_eq!(panel.set("ci", &widget_text(None, "Again")), Response::Done);
    assert_eq!(panel.listed(), ["ci"]);
}

#[test]
fn what_tools_made_is_still_theirs_after_a_restart() {
    let mut panel = Panel::new("host-restart");
    assert_eq!(panel.set("ci", &widget_text(None, "Build")), Response::Done);
    panel.write_by_hand("mine", "Mine");

    let mut panel = panel.restarted();
    assert_eq!(panel.listed(), ["ci"]);
    assert_eq!(panel.set("ci", &widget_text(None, "Built")), Response::Done);
    assert_eq!(panel.remove("mine"), refused(NO_SUCH_WIDGET));
    assert_eq!(panel.remove("ci"), Response::Done);
    assert_eq!(panel.shown(), titled(&[("mine", "Mine")]));
}

#[test]
fn a_damaged_record_leaves_every_widget_with_the_user() {
    let mut panel = Panel::new("host-damaged");
    assert_eq!(panel.set("ci", &widget_text(None, "Build")), Response::Done);
    let record = panel.folder.data_dir().path(RECORD).unwrap();
    for damage in [
        "not json",
        r#"{"made":["ci"]}"#,
        r#"{"made":{"../ci":1}}"#,
        r#"{"made":{"ci":"abc"}}"#,
    ] {
        fs::write(&record, damage).unwrap();
        let mut again = ToolWidgets::open(panel.folder.data_dir());
        assert_eq!(again.list(), Vec::<String>::new(), "{damage}");
        assert!(!again.remove("ci"), "{damage}");
        assert_eq!(
            again.set("ci", &json::parse(&widget_text(None, "X")).unwrap()),
            Err(NOT_A_TOOLS.to_owned()),
            "{damage}"
        );
    }
    assert_eq!(panel.shown(), titled(&[("ci", "Build")]));
    // What was in the record is set aside, not thrown away.
    let names = TestDir::names_in(panel.folder.data_dir().root());
    assert!(names.contains(&format!("{RECORD}.bad-1")), "{names:?}");
}

#[test]
fn a_full_folder_is_told_in_a_sentence() {
    let mut panel = Panel::new("host-full");
    for number in 0..WIDGETS_MAX {
        let id = format!("w{number:02}");
        assert_eq!(panel.set(&id, &widget_text(None, "W")), Response::Done);
    }
    assert_eq!(
        panel.set("one-more", &widget_text(None, "W")),
        refused("There are too many widgets. Remove one first.")
    );
    // Replacing one of them still works.
    assert_eq!(panel.set("w00", &widget_text(None, "New")), Response::Done);
    assert_eq!(panel.listed().len(), WIDGETS_MAX);
}

#[test]
fn a_widget_the_user_removed_does_not_come_back_by_a_tool() {
    let dir = TestDir::new("widgets-host-removed");
    let mut tools = ToolWidgets::open(dir.data_dir());
    let widget = json::parse(
        r#"{"version": 1, "title": "Mine", "size": "small",
            "elements": [{"type": "text", "text": "Hello"}]}"#,
    )
    .unwrap();
    tools.set("mine", &widget).unwrap();
    store::discard(&dir.data_dir(), "mine.json").unwrap();
    assert!(tools.list().is_empty());
    assert_eq!(tools.set("mine", &widget), Err(USER_REMOVED.to_owned()));
    assert!(
        dir.data_dir()
            .path("widgets/trash/mine.json")
            .unwrap()
            .exists()
    );
    tools.set("mine-2", &widget).unwrap();
}
