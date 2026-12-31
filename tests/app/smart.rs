//! The counters of habits, from the panel to the file of the profile.

use notch::settings::pages::Page;
use notch::smart::front::{FrontWindow, WindowId};

use crate::support::{App, on_a_hidden_desktop};

const HABITS: &str = "habits.txt";

fn editor() -> FrontWindow {
    FrontWindow {
        window: WindowId::from_raw(7),
        process: "sample.exe".to_owned(),
        window_class: "Sample".to_owned(),
    }
}

fn habits(app: &App) -> String {
    let file = app.profile.data_dir().join(HABITS);
    std::fs::read_to_string(file).unwrap_or_default()
}

#[test]
fn the_page_used_from_an_app_is_counted_when_the_panel_leaves() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("habits");
        app.fakes().front.put(Some(editor()));
        app.open(Page::Calendar);
        assert_eq!(habits(&app), "");
        app.leave();
        assert!(habits(&app).contains("page\tsample\tcalendar\t1000"));
        app.assert_asleep();

        // The page the user went to counts, not the one it opened on.
        app.open(Page::Calendar);
        app.open(Page::Notes);
        app.leave();
        assert!(habits(&app).contains("page\tsample\tnotes\t1000"));

        // Without an app in front there is nothing to learn.
        app.fakes().front.put(None);
        let before = habits(&app);
        app.open(Page::Media);
        app.leave();
        assert_eq!(habits(&app), before);
    });
}

#[test]
fn a_file_that_cannot_be_written_takes_nothing_down() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("habits-blocked");
        // A folder where the file should be: writing it fails.
        std::fs::create_dir_all(app.profile.data_dir().join(HABITS)).unwrap();
        app.fakes().front.put(Some(editor()));
        app.open(Page::Calendar);
        app.leave();
        app.assert_asleep();
    });
}
