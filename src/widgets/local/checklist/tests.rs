use super::*;
use crate::storage::testing::TestDir;
use crate::strings::Lang;
use crate::widgets::parse::widget_text;

fn checklist(id: &str, names: &[&str]) -> Widget {
    let items: Vec<String> = names
        .iter()
        .map(|name| format!(r#"{{"label":"{name}","check":"{name}"}}"#))
        .collect();
    let text = format!(
        r#"{{"id":"{id}","title":"T","source":{{"type":"checklist"}},
            "elements":[{{"type":"list","items":[{}]}}]}}"#,
        items.join(",")
    );
    widget_text(&text, Lang::En).unwrap()
}

fn ticked<'a>(widget: &'a Widget, ticks: &Ticks) -> Vec<&'a str> {
    names(widget)
        .into_iter()
        .filter(|name| ticks.is_ticked(name))
        .collect()
}

#[test]
fn the_names_come_from_every_list_in_the_order_shown() {
    let text = r#"{"id":"w","title":"T","source":{"type":"checklist"},"elements":[
        {"type":"list","items":[{"label":"a","check":"one"},{"label":"plain"}]},
        {"type":"row","items":[
            {"type":"list","items":[{"label":"b","check":"two"}]},
            {"type":"row","items":[{"type":"list","items":[{"label":"c","check":"three"}]}]}
        ]}]}"#;
    let widget = widget_text(text, Lang::En).unwrap();
    assert_eq!(names(&widget), ["one", "two", "three"]);

    let other = r#"{"id":"w","title":"T","elements":[{"type":"text","text":"x"}]}"#;
    assert!(names(&widget_text(other, Lang::En).unwrap()).is_empty());
}

#[test]
fn a_tick_is_saved_and_read_back() {
    let folder = TestDir::new("checklist-toggle");
    let dir = folder.data_dir();
    let widget = checklist("groceries", &["milk", "bread", "eggs"]);
    assert!(load(&dir, &widget).is_empty());

    let ticks = toggle(&dir, &widget, "bread").unwrap();
    assert_eq!(ticked(&widget, &ticks), ["bread"]);
    let ticks = toggle(&dir, &widget, "milk").unwrap();
    assert_eq!(ticked(&widget, &ticks), ["milk", "bread"]);
    assert_eq!(load(&dir, &widget), ticks);
    assert_eq!(ticks.len(), 2);

    let ticks = toggle(&dir, &widget, "bread").unwrap();
    assert_eq!(ticked(&widget, &ticks), ["milk"]);
    assert_eq!(load(&dir, &widget), ticks);

    assert_eq!(
        TestDir::names_in(&dir.root().join("widgets")),
        ["groceries.state.json"]
    );
    let saved = dir.read("widgets/groceries.state.json").unwrap().unwrap();
    let saved = json::parse_bytes(&saved).unwrap();
    assert_eq!(saved.lookup("version").and_then(Value::as_u64), Some(1));
    assert_eq!(
        saved.lookup("ticked.0").and_then(Value::as_str),
        Some("milk")
    );
}

#[test]
fn each_widget_has_its_own_ticks() {
    let folder = TestDir::new("checklist-own");
    let dir = folder.data_dir();
    let first = checklist("first", &["a", "b"]);
    let second = checklist("second", &["a", "b"]);
    toggle(&dir, &first, "a").unwrap();
    assert!(load(&dir, &second).is_empty());
    toggle(&dir, &second, "b").unwrap();
    assert_eq!(ticked(&first, &load(&dir, &first)), ["a"]);
    assert_eq!(ticked(&second, &load(&dir, &second)), ["b"]);
}

#[test]
fn a_name_the_widget_does_not_have_changes_nothing() {
    let folder = TestDir::new("checklist-unknown");
    let dir = folder.data_dir();
    let widget = checklist("list", &["a"]);
    for name in ["b", "", "../a", "A", "a/../../settings"] {
        assert!(toggle(&dir, &widget, name).unwrap().is_empty(), "{name}");
    }
    // Nothing was written, not even the folder.
    assert!(!dir.root().exists());

    let plain = r#"{"id":"list","title":"T","elements":[{"type":"text","text":"x"}]}"#;
    let plain = widget_text(plain, Lang::En).unwrap();
    assert!(toggle(&dir, &plain, "a").unwrap().is_empty());
    assert!(!dir.root().exists());
}

#[test]
fn ticks_survive_a_changed_widget_for_the_items_that_stay() {
    let folder = TestDir::new("checklist-changed");
    let dir = folder.data_dir();
    let before = checklist("list", &["a", "b", "c"]);
    toggle(&dir, &before, "a").unwrap();
    toggle(&dir, &before, "c").unwrap();

    let after = checklist("list", &["c", "d"]);
    let ticks = load(&dir, &after);
    assert_eq!(ticked(&after, &ticks), ["c"]);
    assert_eq!(ticks.len(), 1);
    // Saving again drops what is gone.
    let ticks = toggle(&dir, &after, "d").unwrap();
    assert_eq!(ticks.len(), 2);
    assert!(load(&dir, &before).is_ticked("c"));
    assert!(!load(&dir, &before).is_ticked("a"));
}

#[test]
fn a_damaged_state_file_gives_no_ticks_and_is_kept_aside() {
    let damaged: [&[u8]; 12] = [
        b"",
        b"not json",
        b"[]",
        b"{}",
        br#"{"version":1}"#,
        br#"{"version":2,"ticked":["a"]}"#,
        br#"{"version":1,"ticked":"a"}"#,
        br#"{"version":1,"ticked":[1]}"#,
        br#"{"version":1,"ticked":["../a"]}"#,
        br#"{"version":1,"ticked":["A b"]}"#,
        br#"{"version":1,"ticked":[["a"]]}"#,
        b"\xff\xfe\x00",
    ];
    for (number, bytes) in damaged.iter().enumerate() {
        let folder = TestDir::new("checklist-damaged");
        let dir = folder.data_dir();
        let widget = checklist("list", &["a"]);
        dir.write("widgets/list.state.json", bytes).unwrap();
        assert!(load(&dir, &widget).is_empty(), "case {number}");
        let names = TestDir::names_in(&dir.root().join("widgets"));
        assert_eq!(
            names,
            ["list.state.json", "list.state.json.bad-1"],
            "case {number}"
        );
        // A tick after that starts a fresh file.
        assert!(toggle(&dir, &widget, "a").unwrap().is_ticked("a"));
        assert!(load(&dir, &widget).is_ticked("a"));
    }
}

#[test]
fn a_state_file_that_is_too_large_is_not_used() {
    let folder = TestDir::new("checklist-large");
    let dir = folder.data_dir();
    let widget = checklist("list", &["a"]);
    let padding = " ".repeat(STATE_MAX_BYTES);
    let text = format!(r#"{{"version":1,"ticked":["a"]{padding}}}"#);
    dir.write("widgets/list.state.json", text.as_bytes())
        .unwrap();
    assert!(load(&dir, &widget).is_empty());
}

#[test]
fn the_data_counts_what_is_done() {
    let folder = TestDir::new("checklist-data");
    let dir = folder.data_dir();
    let widget = checklist("list", &["a", "b", "c", "d"]);
    let number = |data: &Value, path: &str| data.lookup(path).and_then(Value::as_f64);

    let none = data(&widget, &Ticks::default());
    assert_eq!(number(&none, "done"), Some(0.0));
    assert_eq!(number(&none, "left"), Some(4.0));
    assert_eq!(number(&none, "total"), Some(4.0));
    assert_eq!(number(&none, "percent"), Some(0.0));
    assert_eq!(
        none.lookup("ticked.a").and_then(Value::as_bool),
        Some(false)
    );

    toggle(&dir, &widget, "b").unwrap();
    let ticks = toggle(&dir, &widget, "d").unwrap();
    let some = data(&widget, &ticks);
    assert_eq!(number(&some, "done"), Some(2.0));
    assert_eq!(number(&some, "left"), Some(2.0));
    assert_eq!(number(&some, "percent"), Some(50.0));
    assert_eq!(some.lookup("ticked.b").and_then(Value::as_bool), Some(true));
    assert_eq!(
        some.lookup("ticked.c").and_then(Value::as_bool),
        Some(false)
    );
}

#[test]
fn the_state_file_stays_inside_the_widgets_folder() {
    for id in ["a", "my-list", "list_2", "0"] {
        let id = WidgetId::parse(id).unwrap();
        let name = state_file(&id);
        assert_eq!(name, format!("widgets/{}.state.json", id.as_str()));
        let folder = TestDir::new("checklist-path");
        let dir = folder.data_dir();
        let path = dir.path(&name).unwrap();
        assert_eq!(path.parent(), Some(dir.root().join("widgets").as_path()));
    }
}
