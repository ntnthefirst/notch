//! Whether the panel is glass or solid, from what Windows says to the
//! colours of the page. The blur behind it only pretends here.

use notch::app::parts::Ask;
use notch::look::{Facts, Look};
use notch::platform::service_window::message;
use notch::platform::{app_window, window};
use notch::reveal::State;
use notch::settings::appearance::{Colours, Surface};
use notch::settings::pages::Page;
use notch::theme::Palette;

use crate::support::{App, SETTLE_MS, on_a_hidden_desktop};

fn colours(app: &App) -> Palette {
    app.look(|_, cx| *cx.env.palette)
}

/// Windows says that something about the PC changed.
fn learn(app: &App, facts: Facts) {
    app.facts.set(facts);
    app.deliver(message::DISPLAY_CHANGE, 32, 0);
}

/// What the panel looked like in the frames that come of `change`.
fn painted_after(app: &App, change: impl FnOnce()) -> Vec<Look> {
    app.painted.borrow_mut().clear();
    change();
    app.pass(100);
    app.painted.borrow().clone()
}

#[test]
fn the_page_takes_the_colours_of_the_panel_it_stands_on() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("glass");
        app.open(Page::Home);
        // The calendars come from a thread of their own, with a frame.
        app.until(|app| app.look(|_, cx| cx.models.planner.is_some()));
        app.pass(SETTLE_MS);
        assert_eq!(colours(&app), Look::Solid.palette(false));

        let painted = painted_after(&app, || learn(&app, Facts::IDEAL));
        assert_eq!(painted, [Look::Glass]);
        assert_eq!(colours(&app), Look::Glass.palette(false));

        let saving = Facts {
            battery_saver: Some(true),
            ..Facts::IDEAL
        };
        let painted = painted_after(&app, || learn(&app, saving));
        assert_eq!(painted, [Look::Solid]);
        assert_eq!(colours(&app), Look::Solid.palette(false));

        learn(&app, Facts::IDEAL);
        app.pass(100);
        assert_eq!(colours(&app), Look::Glass.palette(false));
        let painted = painted_after(&app, || {
            app.stage().ask(Ask::Settings(Box::new(|settings| {
                settings.appearance.surface = Surface::Solid;
            })));
        });
        assert_eq!(painted, [Look::Solid]);
        assert_eq!(colours(&app), Look::Solid.palette(false));

        // Out of sight there is nothing to draw, whatever changes.
        app.put_away();
        let painted = painted_after(&app, || learn(&app, saving));
        assert!(painted.is_empty());
        app.assert_asleep();
    });
}

#[test]
fn light_and_dark_change_under_an_open_panel_in_one_frame() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("light");
        app.open(Page::Home);
        app.until(|app| app.look(|_, cx| cx.models.planner.is_some()));
        app.pass(SETTLE_MS);
        assert_eq!(colours(&app), Look::Solid.palette(false));

        let painted = painted_after(&app, || {
            app.desk.light_apps.set(true);
            // Windows sends this one and does not let it be queued.
            let service = window::find(&app.service_class()).unwrap();
            app_window::send_key(service, message::SETTING_CHANGE, 0);
        });
        assert_eq!(painted, [Look::Solid]);
        assert_eq!(colours(&app), Look::Solid.palette(true));

        let choose = |colours| {
            app.stage().ask(Ask::Settings(Box::new(move |settings| {
                settings.appearance.colours = colours;
            })));
        };
        let painted = painted_after(&app, || choose(Colours::Dark));
        assert_eq!(painted, [Look::Solid]);
        assert_eq!(colours(&app), Look::Solid.palette(false));
        choose(Colours::Automatic);
        app.pass(100);
        assert_eq!(colours(&app), Look::Solid.palette(true));
    });
}

#[test]
fn glass_that_fails_leaves_the_page_on_a_solid_panel_in_the_same_frame() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("no-blur");
        learn(&app, Facts::IDEAL);
        app.open(Page::Calendar);
        // The calendars come from a thread of their own, with frames.
        app.until(|app| app.look(|_, cx| cx.models.planner.is_some()));
        app.pass(SETTLE_MS);
        assert_eq!(colours(&app), Look::Glass.palette(false));
        let shown = app.look(|host, _| host.kit().frame().elements().len());

        app.no_blur.set(true);
        let frames = app.frames();
        let painted = painted_after(&app, || app.stage().ask(Ask::Redraw));
        assert_eq!(painted, [Look::Solid]);
        assert_eq!(app.frames(), frames + 1);
        assert_eq!(colours(&app), Look::Solid.palette(false));
        assert_eq!(app.state(), State::Open);
        assert_eq!(app.page(), Some(Page::Calendar));
        let elements = app.look(|host, _| host.kit().frame().elements().len());
        assert_eq!(elements, shown);
    });
}
