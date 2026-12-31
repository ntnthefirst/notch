//! The widgets, from their folder to the page.

use notch::ipc::{Request, Response};
use notch::json;
use notch::settings::pages::Page;
use notch::ui::Id;

use crate::requests::tool;
use crate::support::{App, on_a_hidden_desktop};

const PAGE: Id = Id::new("widgets");

fn card(widget: &str) -> Id {
    PAGE.child("card").child(widget)
}

#[test]
fn a_widget_of_the_user_and_one_of_a_tool_come_on_the_page() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("widgets-page");
        app.open(Page::Widgets);
        // An empty folder shows a button to what there is to add.
        app.until(|app| app.shows(PAGE.child("pick")));
        app.click(PAGE.child("pick"));
        app.pass(500);
        app.click(PAGE.child("tile").child("checklist"));
        app.pass(500);
        if app.shows(PAGE.child("back")) {
            app.click(PAGE.child("back"));
        }
        app.pass(500);
        let has = |app: &App, id: &str| {
            app.look(|_, cx| cx.models.widgets.is_some_and(|board| board.has(id)))
        };
        assert!(has(&app, "checklist"));

        let widget = json::parse(
            r#"{"version": 1, "id": "build", "title": "Build",
                "elements": [{"type": "text", "text": "Green"}]}"#,
        );
        let answer = app.call(Request::SetWidget {
            client: tool(),
            id: "build".to_owned(),
            widget: widget.unwrap(),
        });
        assert_eq!(answer, Ok(Response::Done));
        app.until(|app| has(app, "build"));
        // Neither asks anything of a server.
        assert!(app.fakes().network.asked().is_empty());

        app.leave();
        app.assert_asleep();
    });
}

#[test]
fn a_widget_that_asks_a_server_does_so_only_on_screen() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("widgets-server");
        let widget = r#"{"version": 1, "id": "far", "title": "Far",
            "source": {"type": "https", "url": "https://example.com/far.json"},
            "elements": [{"type": "text", "text": "Waiting"}]}"#;
        let answer = app.call(Request::SetWidget {
            client: tool(),
            id: "far".to_owned(),
            widget: json::parse(widget).unwrap(),
        });
        assert_eq!(answer, Ok(Response::Done));
        app.pass(5_000);
        assert!(app.fakes().network.asked().is_empty());

        app.open(Page::Widgets);
        app.until(|app| !app.fakes().network.asked().is_empty());
        app.until(|app| app.shows(card("far")));
        app.leave();
        app.assert_asleep();
    });
}
