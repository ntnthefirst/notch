//! The pages on the panel of the running app, from the message of a click
//! to the fake that hears of it.

use notch::app::parts::Ask;
use notch::media::players::MediaEvent;
use notch::media::players::fake::Call;
use notch::media::{Command, Control, Kind, Playback, SessionId, Snapshot, Status, Track, Update};
use notch::pages::{Effect, Link, Wants};
use notch::platform::keys::Held;
use notch::platform::message::Message;
use notch::platform::service_window::{message, timer};
use notch::platform::window::{self, WindowId};
use notch::reveal::State;
use notch::settings::pages::{Opens, Page};
use notch::ui::Id;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_CONTROL, VK_ESCAPE, VK_TAB};
use windows::Win32::UI::WindowsAndMessaging::KillTimer;

use crate::support::{App, ON_PANEL, SETTLE_MS, on_a_hidden_desktop};

const PLAY: Id = Id::new("media").child("play");
/// More numbers than the panel gives to its timers.
const TIMERS: usize = 32;
const SONG: SessionId = SessionId(1);

/// A player starts to play a song.
pub fn song() -> MediaEvent {
    MediaEvent::Update(Update::Added(Box::new(Snapshot {
        id: SONG,
        app_id: "Player.exe".to_owned(),
        track: Track {
            title: "Song".to_owned(),
            ..Track::default()
        },
        playback: Playback {
            status: Status::Playing,
            kind: Kind::Music,
            controls: Control::ALL.into_iter().collect(),
            rate: 1.0,
            ..Playback::default()
        },
        timeline: None,
    })))
}

impl App {
    pub fn page(&self) -> Option<Page> {
        self.look(|host, _| host.current())
    }

    fn key(&self, code: u16) {
        window::send(self.panel_window(), Message::KeyDown(code));
        window::send(self.panel_window(), Message::KeyUp(code));
    }

    /// The timers that run for the panel and for the parts. Windows only
    /// says whether there is one when it stops it.
    fn timers(&self) -> Vec<usize> {
        let service = window::find(&self.service_class()).unwrap();
        let running = |window: WindowId, number: usize| {
            // SAFETY: the call takes plain values, and the window is one
            // of this thread.
            unsafe { KillTimer(window.hwnd(), number) }.is_ok()
        };
        let of_panel = (1..=TIMERS).filter(|number| running(self.panel_window(), *number));
        let of_parts = running(service, timer::PARTS).then_some(timer::PARTS);
        of_panel.chain(of_parts).collect()
    }

    /// Nothing is drawn, wanted or waited for, however long it takes.
    pub fn assert_asleep(&self) {
        let frames = self.frames();
        self.pass(10_000);
        self.running.panel().remote().redraw();
        assert_eq!(self.frames(), frames);
        assert_eq!(self.timers(), Vec::<usize>::new());
        assert_eq!(self.stage().wants(), Wants::NONE);
    }
}

#[test]
fn the_panel_opens_on_a_page_and_leaves_nothing_running() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("open");
        app.assert_asleep();
        app.open(Page::Home);
        assert_eq!(app.page(), Some(Page::Home));
        assert!(app.look(|host, _| !host.kit().frame().elements().is_empty()));
        assert_ne!(app.stage().wants(), Wants::NONE);

        // The user is done with it: it goes back into the notch by itself.
        app.key(VK_ESCAPE.0);
        app.leave();
        app.assert_asleep();
        app.open(Page::Media);
        assert_eq!(app.page(), Some(Page::Media));
        app.put_away();
        app.assert_asleep();
    });
}

#[test]
fn another_page_comes_by_the_switcher_and_by_the_keyboard() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("switch");
        app.open(Page::Home);
        let pages = app.look(|host, _| host.pages().to_vec());
        let tabs = app.look(|host, _| {
            let elements = host.kit().frame().elements();
            let tabs = elements
                .iter()
                .filter(|element| matches!(element.role, notch::ui::Role::Tab));
            tabs.map(|tab| tab.id).collect::<Vec<_>>()
        });
        app.click(tabs[1]);
        app.pass(SETTLE_MS);
        assert_eq!(app.page(), Some(pages[1]));
        app.desk.held.set(Held {
            ctrl: true,
            ..Held::default()
        });
        window::send(app.panel_window(), Message::KeyDown(VK_CONTROL.0));
        app.key(VK_TAB.0);
        app.pass(SETTLE_MS);
        assert_eq!(app.page(), Some(pages[2]));
    });
}

#[test]
fn a_click_on_play_reaches_the_player() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("play");
        let players = &app.fakes().players;
        app.until(|app| app.fakes().players.is_watched());
        players.tell(song());
        assert_eq!(window::pump(), None);
        app.open(Page::Media);
        app.click(PLAY);
        let sent = |call: &Call| matches!(call, Call::Send(SONG, Command::Pause));
        assert_eq!(players.calls().iter().filter(|call| sent(call)).count(), 1);
        assert_eq!(app.state(), State::Open);

        // The sound is listened to for the wave, and only while it shows.
        assert!(app.fakes().listening.bands().is_some());
        assert!(!app.timers().is_empty());
        app.put_away();
        assert!(app.fakes().listening.bands().is_none());
        app.assert_asleep();
    });
}

#[test]
fn a_link_opens_beside_the_panel() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("link");
        let link = Link::parse("https://example.com/a").unwrap();
        app.stage().ask(Ask::Do(Effect::OpenLink(link)));
        app.until(|app| !app.fakes().opener.opened().is_empty());
        // An early ring of the timer changes nothing.
        app.deliver(message::TIMER, timer::PARTS, 0);
        app.assert_asleep();
    });
}

#[test]
fn the_panel_opens_on_the_page_the_settings_say() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("opening");
        app.stage().ask(Ask::Settings(Box::new(|settings| {
            settings.pages.opens = Opens(Some(Page::Calendar));
            settings.pages.remember = false;
        })));
        app.stage().ask(Ask::Open(None));
        app.point_at(ON_PANEL);
        app.pass(SETTLE_MS);
        assert_eq!(app.page(), Some(Page::Calendar));
        app.put_away();
        // Asked for by name, another page comes. Only this once.
        app.open(Page::Media);
        app.put_away();
        app.stage().ask(Ask::Open(None));
        app.pass(100);
        assert_eq!(app.page(), Some(Page::Calendar));
    });
}

#[test]
fn the_panel_goes_on_where_it_was_also_after_a_restart() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("remember");
        app.open(Page::Notes);
        app.put_away();
        let kept = app.stored_settings().pages.last;
        assert_eq!(kept, Opens(Some(Page::Notes)));
        app.stage().ask(Ask::Open(None));
        app.pass(100);
        assert_eq!(app.page(), Some(Page::Notes));
        app.put_away();
        // A page that has nothing to show any more makes way for the first.
        app.open(Page::Widgets);
        app.put_away();
        app.stage().ask(Ask::Open(None));
        app.pass(100);
        assert_eq!(app.page(), Some(Page::Home));
    });
}
