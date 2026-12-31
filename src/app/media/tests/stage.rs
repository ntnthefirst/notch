//! The media part with every port a fake, a song that plays and a talk
//! that waits.

use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::app::media::{MediaPart, MediaPorts, Seat, Wake};
use crate::appicons::AppIcons;
use crate::appicons::fake::FakeIcons;
use crate::calls::port::fake::FakeCalls;
use crate::calls::{OpenWindow, WindowId};
use crate::geometry::Rect;
use crate::live_view::port::fake::FakeLiveView;
use crate::media::listening::fake::FakeListening;
use crate::media::players::MediaEvent;
use crate::media::players::fake::{Call, FakePlayers};
use crate::media::{
    ArtworkId, Command, Control, Kind, Playback, SessionId, Snapshot, Status, TimelineReading,
    Track, Update,
};
use crate::pages::media::MediaEffect;
use crate::pages::{Effect, Models, Want, Wants};
use crate::platform::px::{PxPoint, PxSize};
use crate::platform::window::WindowId as PanelId;
use crate::sound::fake::FakeSound;
use crate::sound::{Level as SoundLevel, OutputDevice};
use crate::strings::Lang;

pub(super) const PANEL: PanelId = PanelId::from_raw(1);
pub(super) const SONG: SessionId = SessionId(1);
pub(super) const TALK: SessionId = SessionId(2);
pub(super) const COVER: ArtworkId = ArtworkId(7);
pub(super) const BROWSER: WindowId = WindowId(40);
pub(super) const SEAT: Seat = Seat {
    frame: Rect::new(16.0, 40.0, 272.0, 152.0),
    panel: PxPoint::new(100, 0),
    scale: 1.0,
};

pub(super) struct Stage {
    pub part: MediaPart,
    pub players: FakePlayers,
    pub listening: FakeListening,
    pub sound: FakeSound,
    pub live: FakeLiveView,
    pub calls: FakeCalls,
    pub woken: Arc<AtomicU32>,
    pub now: Cell<u64>,
}

pub(super) fn session(id: SessionId, app: &str, title: &str, status: Status) -> MediaEvent {
    MediaEvent::Update(Update::Added(Box::new(Snapshot {
        id,
        app_id: app.to_owned(),
        track: Track {
            title: title.to_owned(),
            artwork: (id == SONG).then_some(COVER),
            ..Track::default()
        },
        playback: Playback {
            status,
            kind: Kind::Music,
            controls: Control::ALL.into_iter().collect(),
            rate: 1.0,
            ..Playback::default()
        },
        timeline: Some(TimelineReading {
            start_ms: 0,
            end_ms: 200_000,
            min_seek_ms: 0,
            max_seek_ms: 200_000,
            position_ms: 10_000,
            age_ms: 0,
        }),
    })))
}

impl Stage {
    /// A song that plays and a talk that waits, on an output at 40%.
    pub fn new() -> Self {
        let players = FakePlayers::new();
        let listening = FakeListening::new();
        let sound = FakeSound::new();
        let live = FakeLiveView::new();
        sound.put_output(Some(SoundLevel {
            volume: 0.4,
            muted: false,
        }));
        sound.put_outputs(vec![OutputDevice {
            id: "one".to_owned(),
            name: "Speakers".to_owned(),
            is_default: true,
        }]);
        let woken = Arc::new(AtomicU32::new(0));
        let count = Arc::clone(&woken);
        let ports = MediaPorts {
            players: Box::new(players.clone()),
            listening: Box::new(listening.clone()),
            sound: Box::new(sound.clone()),
            live_view: Box::new(live.clone()),
        };
        let wake: Wake = Arc::new(move || {
            count.fetch_add(1, Ordering::SeqCst);
        });
        let part = MediaPart::new(ports, FakeIcons::new().maker(), Lang::En, wake);
        let mut stage = Self {
            part,
            players,
            listening,
            sound,
            live,
            calls: FakeCalls::new(),
            woken,
            now: Cell::new(1_000_000),
        };
        stage.part.start(stage.now.get());
        stage.tell(session(SONG, "Spotify.exe", "Song", Status::Playing));
        stage.tell(session(TALK, "MSEdge", "Talk", Status::Paused));
        stage
    }

    pub fn tell(&mut self, event: MediaEvent) -> bool {
        self.players.tell(event);
        self.part.heard(self.now.get())
    }

    pub fn follow(&mut self, wants: &[Want]) -> bool {
        let wants = wants.iter().fold(Wants::NONE, |all, want| all.with(*want));
        self.part.follow(wants, 1.0, &self.calls, self.now.get())
    }

    /// The media page is on screen and something plays.
    pub fn show(&mut self) -> bool {
        self.follow(&[Want::Players, Want::Artwork, Want::Spectrum])
    }

    /// Ends the search for the icons of the players. They are found on
    /// another thread, and each is news at a moment no test can know.
    pub fn without_icons(&mut self) {
        // Letting go of the old ones waits for their thread to end.
        self.part.icons = AppIcons::new(FakeIcons::new().maker(), || {});
    }

    pub fn ask(&mut self, effect: MediaEffect) {
        let effect = Effect::MediaPage(effect);
        assert!(self.part.carry_out(&effect, PANEL, self.now.get()));
    }

    pub fn wait(&self, ms: u64) {
        self.now.set(self.now.get() + ms);
    }

    pub fn lent<T>(&self, look: impl FnOnce(&Models<'_>) -> T) -> T {
        let mut models = Models::default();
        self.part.lend(&mut models);
        look(&models)
    }

    pub fn position(&self) -> u64 {
        let now = self.now.get();
        self.lent(|models| models.media.unwrap().position_ms(SONG, now).unwrap())
    }

    pub fn sent(&self) -> Vec<Command> {
        let sent = |call: &Call| match call {
            Call::Send(_, command) => Some(*command),
            _ => None,
        };
        self.players.calls().iter().filter_map(sent).collect()
    }

    pub fn trouble(&self) -> Option<String> {
        self.lent(|models| models.around.trouble.map(str::to_owned))
    }

    /// Puts the window of the talk on the desk and lets the user pick it.
    pub fn watch_talk(&mut self) {
        self.calls.put_windows(vec![OpenWindow {
            id: BROWSER,
            process: "msedge.exe".to_owned(),
            title: "Talk".to_owned(),
            class: String::new(),
        }]);
        self.live.put_window(BROWSER, PxSize::new(1_600, 900));
        self.ask(MediaEffect::Choose(TALK));
        self.show();
        self.ask(MediaEffect::WatchLive);
    }
}
