//! The notifications, from what Windows lists to the page, and what a
//! focus session holds back.

use notch::app::parts::Ask;
use notch::notifications::Content;
use notch::notifications::Notification;
use notch::notifications::{Access, ListenError};
use notch::opener::fake::Opened;
use notch::pages::Effect;
use notch::pages::focus::FocusEffect;
use notch::settings::pages::Page;
use notch::ui::Id;

use crate::support::{App, NINE, on_a_hidden_desktop};

const PAGE: Id = Id::new("notifications");

fn note(id: u64, after_ms: u64) -> Notification {
    Notification {
        id,
        app_id: "Chat".to_owned(),
        app_name: "Chat".to_owned(),
        title: Content::new("Title"),
        body: Content::new("Body"),
        arrived_unix_ms: NINE + after_ms,
    }
}

impl App {
    /// How many notifications are kept and how many of those are held.
    fn counted(&self) -> (usize, usize) {
        self.look(|_, cx| {
            let state = cx.models.notifications.as_ref();
            state.map_or((0, 0), |s| (s.center.count(), s.center.held_count()))
        })
    }
}

#[test]
fn nothing_is_read_until_the_page_is_looked_at_and_presses_reach_windows() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("notes-page");
        let inbox = app.fakes().inbox.clone();
        inbox.answer_with(Access::Allowed);
        inbox.put(Ok(vec![note(1, 1)]));
        app.open(Page::Home);
        app.leave();
        assert_eq!(inbox.fetches(), 0);

        app.open(Page::Notifications);
        app.until(|app| app.shows(PAGE.child("allow")));
        app.click(PAGE.child("allow"));
        app.until(|app| app.shows(PAGE.child("line").item(1)));
        assert_eq!(inbox.requests(), 1);

        inbox.put(Ok(vec![note(1, 1), note(2, 2)]));
        inbox.report();
        app.until(|app| app.shows(PAGE.child("line").item(2)));

        app.pass(200);
        app.click(PAGE.child("open"));
        app.until(|app| !app.fakes().opener.opened().is_empty());
        assert_eq!(
            app.fakes().opener.opened(),
            [Opened::App("Chat".to_owned())]
        );

        app.open(Page::Notifications);
        app.until(|app| app.shows(PAGE.child("clear")));
        app.click(PAGE.child("clear"));
        app.until(|app| app.counted() == (0, 0));

        inbox.put(Ok(vec![note(1, 1), note(2, 2), note(3, 3)]));
        inbox.report();
        app.until(|app| app.shows(PAGE.child("line").item(3)));
        app.pass(200);
        app.click(PAGE.child("mute"));
        app.until(|app| app.shows(PAGE.child("unmute")));
        app.leave();
        let fetched = inbox.fetches();
        app.assert_asleep();
        assert_eq!(inbox.fetches(), fetched);
    });
}

#[test]
fn an_inbox_that_fails_says_so() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("notes-fail");
        let inbox = app.fakes().inbox.clone();
        inbox.fail_with(Some(ListenError::Unavailable(1)));
        app.open(Page::Notifications);
        app.until(|app| app.shows(PAGE.child("state")));
        app.leave();
        app.assert_asleep();
    });
}

#[test]
fn a_session_holds_what_arrives_and_lets_it_go_at_the_end() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("notes-held");
        let inbox = app.fakes().inbox.clone();
        inbox.allow(Access::Allowed);
        inbox.give_reports(true);
        // What was there before the session is not held.
        inbox.put(Ok(vec![note(1, 1)]));
        let focus = |effect| app.stage().ask(Ask::Do(Effect::Focus(effect)));
        focus(FocusEffect::Start(25 * 60_000));
        app.until(|app| app.counted() == (1, 0));

        inbox.put(Ok(vec![note(1, 1), note(2, 2), note(3, 3)]));
        inbox.report();
        app.until(|app| app.counted() == (1, 2));
        let held = app.look(|_, cx| {
            cx.models
                .focus
                .map(|s| s.held().by_app().iter().map(|app| app.1).sum::<u32>())
        });
        assert_eq!(held, Some(2));

        focus(FocusEffect::Stop);
        assert_eq!(app.counted(), (3, 0));
        app.assert_asleep();
    });
}
