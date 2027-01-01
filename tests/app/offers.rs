//! What the notch offers for the app in front, once the user has brought
//! it up, and what a press on it does.

use notch::calls::{OpenWindow, WindowId as CallWindow};
use notch::hotkeys::Action;
use notch::media::players::MediaEvent;
use notch::media::{Control, Kind, Playback, SessionId, Snapshot, Status, Track, Update};
use notch::pages::tray::model::View;
use notch::platform::px::PxSize;
use notch::platform::service_window::message;
use notch::platform::window;
use notch::reveal::State;
use notch::settings::pages::Page;
use notch::smart::context::Offer;
use notch::smart::document::{NoDocument, Program};
use notch::smart::front::{FrontWindow, WindowId};
use notch::strings::{Lang, Text};
use notch::theme::smart::CONTEXT_OFFER_MS;
use notch::ui::Id;

use crate::support::{App, SETTLE_MS, on_a_hidden_desktop};

const TILE: Id = Id::new("home").child("now");
const ACTION: Id = TILE.child("action");
const SECOND: Id = TILE.child("second");
const CONVERT: Id = Id::new("small-notch")
    .child("notice")
    .child("offer")
    .item(Offer::Convert as u64);
const PLAYER: CallWindow = CallWindow(9);

impl App {
    /// This app is in front, as Windows would report it.
    fn works_in(&self, process: &str, window_class: &str) {
        self.fakes().front.put(Some(FrontWindow {
            window: WindowId::from_raw(9),
            process: process.to_owned(),
            window_class: window_class.to_owned(),
        }));
        self.deliver(message::FOREGROUND, 0, 0);
    }

    /// The user brings up the small notch, or puts it away.
    fn toggle(&self) {
        self.deliver(message::HOTKEY, Action::Toggle.id() as usize, 0);
        self.pass(SETTLE_MS);
    }

    fn offers(&self) -> Vec<Offer> {
        self.look(|_, cx| {
            let offers = cx.models.offers.map(|app| app.offers.to_vec());
            offers.unwrap_or_default()
        })
    }
}

#[test]
fn selected_files_are_offered_on_the_notch_the_user_brought_up() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("offer-files");
        let files = vec![app.file("a.txt"), app.file("b.txt")];
        app.fakes().front.select(Ok(files.clone()));
        app.works_in("explorer.exe", "CabinetWClass");
        app.pass(SETTLE_MS);
        // An offer never makes the notch appear.
        assert!(!window::is_visible(app.panel_window()));
        assert_eq!(app.offers(), []);

        app.toggle();
        assert_eq!(app.state(), State::Small);
        app.until(|app| app.shows(CONVERT));
        assert_eq!(app.to_convert(), Vec::<std::path::PathBuf>::new());
        app.press_on(CONVERT);
        assert_eq!(app.page(), Some(Page::Tray));
        assert_eq!(app.to_convert(), files);
        app.leave();
        assert_eq!(app.offers(), []);
    });
}

#[test]
fn an_offer_on_the_notch_makes_room_again_and_is_not_repeated() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("offer-leaves");
        app.fakes().front.select(Ok(vec![app.file("a.txt")]));
        app.works_in("explorer.exe", "CabinetWClass");
        app.toggle();
        app.until(|app| app.shows(CONVERT));
        app.clock.advance_ms(CONTEXT_OFFER_MS);
        let now = app.now_ms();
        app.ring_at_most(now);
        app.pass(SETTLE_MS);
        assert!(!app.shows(CONVERT));
        app.leave();
        app.toggle();
        app.until(|app| !app.offers().is_empty());
        app.pass(SETTLE_MS);
        assert!(!app.shows(CONVERT));
        app.leave();
        // It still stands on the home page.
        app.open(Page::Home);
        app.until(|app| !app.offers().is_empty());
        // The other widgets make room for it first.
        app.pass(SETTLE_MS);
        assert!(app.shows(ACTION));
        assert_eq!(app.offers(), [Offer::Convert]);
        app.leave();
        app.assert_asleep();
    });
}

#[test]
fn a_meeting_app_offers_the_microphone_and_the_mirror() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("offer-meeting");
        app.fakes().sound.put_microphone(Some(false));
        app.works_in("zoom.exe", "ZPPTMainFrmWndClassEx");
        app.open(Page::Home);
        assert_eq!(app.offers(), [Offer::MuteMicrophone, Offer::Mirror]);
        let muted = |app: &App| app.look(|_, cx| cx.models.calls.microphone);
        app.click(ACTION);
        app.pass(200);
        assert_eq!(muted(&app), Some(true));
        app.click(ACTION);
        app.pass(200);
        assert_eq!(muted(&app), Some(false));
        app.click(SECOND);
        app.pass(SETTLE_MS);
        assert_eq!(app.page(), Some(Page::Calls));
        // The camera waits for a press of its own.
        assert!(app.look(|_, cx| cx.models.calls.mirror.is_none()));
        app.leave();
        app.assert_asleep();
    });
}

/// A film plays in the browser that is in front.
fn a_film(app: &App) {
    app.fakes().calls.put_windows(vec![OpenWindow {
        id: PLAYER,
        process: "msedge.exe".to_owned(),
        title: "Film - Microsoft Edge".to_owned(),
        class: "Chrome_WidgetWin_1".to_owned(),
    }]);
    let live = &app.fakes().live_view;
    live.put_window(PLAYER, PxSize::new(1280, 720));
    let film = Snapshot {
        id: SessionId(3),
        app_id: "MSEdge".to_owned(),
        track: Track {
            title: "Film".to_owned(),
            ..Track::default()
        },
        playback: Playback {
            status: Status::Playing,
            kind: Kind::Video,
            controls: Control::ALL.into_iter().collect(),
            rate: 1.0,
            ..Playback::default()
        },
        timeline: None,
    };
    let told = MediaEvent::Update(Update::Added(Box::new(film)));
    app.fakes().players.tell(told);
}

#[test]
fn a_press_on_small_screen_starts_the_live_picture() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("offer-video");
        app.works_in("msedge.exe", "Chrome_WidgetWin_1");
        app.open(Page::Home);
        assert_eq!(app.offers(), []);
        a_film(&app);
        app.until(|app| app.offers() == [Offer::SmallScreen]);
        app.pass(SETTLE_MS);
        assert_eq!(app.fakes().live_view.source(), None);
        app.click(ACTION);
        app.until(|app| app.page() == Some(Page::Media));
        app.pass(SETTLE_MS);
        assert_eq!(app.fakes().live_view.source(), Some(PLAYER));
        app.leave();
        assert_eq!(app.fakes().live_view.source(), None);
        app.assert_asleep();
    });
}

#[test]
fn office_is_asked_for_its_document_only_after_the_press() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("offer-pdf");
        let document = app.fakes().document.clone();
        document.put(Err(NoDocument::NotSaved));
        app.works_in("WINWORD.EXE", "OpusApp");
        app.open(Page::Home);
        assert_eq!(app.offers(), [Offer::SaveAsPdf]);
        assert_eq!(document.asked(), []);
        app.click(ACTION);
        app.pass(SETTLE_MS);
        assert_eq!(app.page(), Some(Page::Tray));
        app.until(|app| app.tray_problem().is_some());
        assert_eq!(document.asked(), [Program::Word]);
        let sentence = Text::DocumentNotSaved.get(Lang::Nl);
        assert_eq!(app.tray_problem().as_deref(), Some(sentence));
        assert_eq!(app.view(), View::Shelf);
        app.leave();
        app.assert_asleep();
    });
}
