//! The home page of the running app: what it shows follows the settings
//! and what the parts have.

use notch::app::parts::Ask;
use notch::pages::{Effect, Want};
use notch::platform::service_window::message;
use notch::settings::home::{Layout, Widget};
use notch::settings::pages::Page;
use notch::shelf::targets::Action;
use notch::system::battery::Reading;
use notch::ui::Id;

use crate::support::{App, SETTLE_MS, on_a_hidden_desktop};

const HOME: Id = Id::new("home");
/// `PBT_APMPOWERSTATUSCHANGE`.
const POWER_CHANGED: usize = 0x000A;

const fn widget(widget: Widget) -> Id {
    HOME.child(widget.code())
}

impl App {
    fn fix(&self, places: [Widget; 3]) {
        self.stage().ask(Ask::Settings(Box::new(move |settings| {
            settings.home.layout = Layout::Fixed;
            [
                settings.home.left,
                settings.home.middle,
                settings.home.right,
            ] = places;
        })));
        self.pass(SETTLE_MS);
    }

    fn battery(&self, percent: u8) {
        self.fakes().meters.put_power(Ok(Reading {
            ac_line: 0,
            battery_flag: 0,
            percent,
            status_flag: 0,
            seconds_left: u32::MAX,
        }));
        self.deliver(message::POWER, POWER_CHANGED, 0);
    }
}

#[test]
fn a_choice_in_the_settings_shows_on_the_open_page() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("home-fixed");
        app.open(Page::Home);
        app.pass(SETTLE_MS);
        assert!(app.shows(widget(Widget::Clock)) && !app.shows(widget(Widget::Notes)));
        app.fix([Widget::Notes, Widget::Calendar, Widget::Clipboard]);
        assert!(app.shows(widget(Widget::Notes)) && app.shows(widget(Widget::Clipboard)));
        assert!(!app.shows(widget(Widget::Clock)));
        app.leave();
        app.assert_asleep();
    });
}

#[test]
fn the_battery_is_followed_while_the_page_shows_and_not_after() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("home-battery");
        app.battery(80);
        app.open(Page::Home);
        app.pass(SETTLE_MS);
        assert!(!app.shows(widget(Widget::Battery)));
        app.battery(12);
        app.pass(SETTLE_MS);
        assert!(app.shows(widget(Widget::Battery)));
        app.leave();
        app.assert_asleep();
        let frames = app.frames();
        app.battery(11);
        assert_eq!(app.frames(), frames);
        app.assert_asleep();
    });
}

#[test]
fn kept_files_have_a_place_and_their_pictures_go_with_the_page() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("home-tray");
        let file = app.file("een.txt");
        app.stage()
            .ask(Ask::Do(Effect::Take(Action::Keep(vec![file]))));
        app.until(|app| app.kept().len() == 1);
        app.open(Page::Home);
        app.pass(SETTLE_MS);
        let (id, _) = app.kept()[0];
        assert!(app.shows(widget(Widget::Tray).child("file").item(id.number())));
        assert!(app.look(|host, cx| host.wants(cx).has(Want::Keepsakes)));
        app.leave();
        app.assert_asleep();
    });
}
