//! What plays, for every page: the players, the picture and the sound of
//! what plays, and the live picture of its window. It owns the ports it
//! asks, keeps the models up to date from what they tell, and carries out
//! what the pages ask of them.
//!
//! # What the run loop calls, and when
//!
//! 1. [`MediaPart::new`] once with the ports, on the thread of the panel,
//!    and [`MediaPart::start`] when the notch is there. `wake` posts a
//!    message to that thread; on it the run loop calls
//!    [`MediaPart::heard`], and draws when the answer is true.
//! 2. [`MediaPart::follow`] with the wants of the host: after every frame,
//!    after all input, and after `heard`. It starts and stops the sources,
//!    and returns whether something it did has to be drawn.
//! 3. [`MediaPart::carry_out`] with every effect that comes back from the
//!    host. The answer is false for one that is not about media. The
//!    panel is drawn again after one that is.
//! 4. [`MediaPart::lend`] for every frame, into the models of the context.
//! 5. [`MediaPart::settle_live`] right after every frame of the open
//!    panel, with where [`VIDEO`](crate::pages::media::VIDEO) stands in
//!    the frame of the kit. With `None` when it is not there, while a page
//!    slides, while the notch grows or shrinks and while it is dragged.
//!    True means that the panel has to be drawn again.
//! 6. [`MediaPart::due`] says when to call `follow` again though nothing
//!    happened: a sentence about something that went wrong goes away.
//! 7. [`MediaPart::release`] when the panel is gone from the screen, and
//!    [`MediaPart::stop`] when the app ends. Closing the panel calls
//!    `settle_live(None)` before it moves.
//!
//! The sound port is also the one of the microphone. Whoever needs that
//! asks through [`MediaPart::sound`].

mod artwork;
mod asked;
mod ear;
mod language;
mod live;
mod news;
mod output;
#[cfg(test)]
mod tests;

use std::sync::Arc;
use std::sync::mpsc::Receiver;

use artwork::Artwork;
use ear::Ear;
use live::Live;
pub use live::Seat;
pub use news::Wake;
use news::{News, Teller};
use output::Output;

use crate::appicons::system::MakeFetch;
use crate::appicons::{AppIcons, AppIdentity, Tile};
use crate::calls::port::Port as Calls;
use crate::live_view::LiveView;
use crate::media::listening::Listening;
use crate::media::players::{self, MediaEvent, Players, Unwatched};
use crate::media::{Media, Session, source};
use crate::pages::media::{Around, Player};
use crate::pages::{AppMark, Models, Sound as Level, Want, Wants};
use crate::sound::{Change, DeviceEvent, Sound};
use crate::strings::Lang;
use crate::theme::media::WAVE_BANDS;
use crate::theme::media_page::{PLAYER_TILE, WAVE_BANDS as SPECTRUM_BANDS};
use crate::theme::pages::APP_MARK;

/// The ports the media part owns, out of [`Ports`](crate::ports::Ports).
pub struct MediaPorts {
    pub players: Box<dyn Players>,
    pub listening: Box<dyn Listening>,
    pub sound: Box<dyn Sound>,
    pub live_view: Box<dyn LiveView>,
}

/// Something that went wrong, and until when it is said.
struct Trouble {
    sentence: String,
    until_ms: u64,
}

pub struct MediaPart {
    players: Box<dyn Players>,
    ear: Ear,
    output: Output,
    live: Live,
    icons: AppIcons,
    teller: Teller,
    news: Receiver<News>,
    lang: Lang,
    scale: f32,
    wants: Wants,

    media: Media,
    /// Why the players cannot be seen at all.
    blind: Option<(Unwatched, String)>,
    trouble: Option<Trouble>,
    /// The app behind every session, and the tile of the current one.
    /// Not `named` means that they have to be looked up again.
    apps: Vec<Player>,
    mark: Option<(String, Tile)>,
    named: bool,
    artwork: Artwork,
}

impl MediaPart {
    pub fn new(ports: MediaPorts, icons: Arc<MakeFetch>, lang: Lang, wake: Wake) -> Self {
        let (teller, news) = news::queue(wake);
        let ready = teller.clone();
        Self {
            players: ports.players,
            ear: Ear::new(ports.listening),
            output: Output::new(ports.sound),
            live: Live::new(ports.live_view),
            icons: AppIcons::new(icons, move || ready.tell(News::Icon)),
            teller,
            news,
            lang,
            scale: 1.0,
            wants: Wants::NONE,
            media: Media::new(),
            blind: None,
            trouble: None,
            apps: Vec::new(),
            mark: None,
            named: false,
            artwork: Artwork::default(),
        }
    }

    /// Starts watching what plays and how loud. Both only tell of changes,
    /// so they cost nothing while there are none.
    pub fn start(&mut self, now_ms: u64) {
        self.watch_players();
        if let Err(error) = self.output.watch(&self.teller) {
            self.say(error.sentence(self.lang), now_ms);
        }
    }

    fn watch_players(&mut self) {
        self.media = Media::new();
        self.artwork.want(None);
        let teller = self.teller.clone();
        let watched = self
            .players
            .watch(Box::new(move |event| teller.tell(News::Player(event))));
        self.blind = watched.err().map(|why| (why, why.sentence(self.lang)));
        // A new watch starts with these on.
        self.players
            .set_timeline_events(self.wants.has(Want::Players));
    }

    /// Takes in what came from other threads. Returns whether the panel
    /// has to be drawn again.
    pub fn heard(&mut self, now_ms: u64) -> bool {
        let mut changed = false;
        while let Ok(news) = self.news.try_recv() {
            changed |= match news {
                News::Player(event) => self.player_said(event, now_ms),
                News::Sound(change) => self.sound_said(change),
                News::Levels(turn, levels) => self.ear.heard(turn, levels),
                News::Deaf(turn, why) => {
                    let matters = self.ear.lost(turn);
                    if matters {
                        self.say(why.sentence(self.lang), now_ms);
                    }
                    matters
                }
                News::Icon => {
                    self.named = false;
                    true
                }
                News::Artwork(id, picture) => self.artwork.unpacked(id, picture),
            };
        }
        changed
    }

    fn player_said(&mut self, event: MediaEvent, now_ms: u64) -> bool {
        let sentence = players::sentence(&event, self.lang);
        match event {
            MediaEvent::Update(update) => {
                let change = self.media.apply(update, now_ms);
                self.named &= !change.changed;
                change.changed
            }
            MediaEvent::Ready => false,
            MediaEvent::Artwork { artwork, bytes, .. } => {
                self.artwork.arrived(artwork, bytes, &self.teller);
                false
            }
            MediaEvent::ArtworkUnavailable { artwork, .. } => self.artwork.unpacked(artwork, None),
            MediaEvent::Refused { .. } => {
                self.say(sentence.unwrap_or_default(), now_ms);
                true
            }
            MediaEvent::Unavailable(error) => {
                let why = Unwatched(error.code().0);
                self.media = Media::new();
                self.blind = Some((why, why.sentence(self.lang)));
                self.named = false;
                true
            }
        }
    }

    fn sound_said(&mut self, change: Change) -> bool {
        match change {
            Change::Output(level) => {
                self.output.level = Some(Level {
                    volume: level.volume,
                    muted: level.muted,
                });
            }
            Change::Devices(event) => {
                self.output.read_level();
                self.output.read_name(self.wants.has(Want::Players));
                if event == DeviceEvent::DefaultOutput {
                    // Listening stays with the output it started on:
                    // `follow` starts it anew.
                    self.ear.stop();
                }
            }
            Change::Microphone(_) => return false,
        }
        true
    }

    /// Finds the name and the tile of every app that plays something.
    fn name_apps(&mut self) {
        self.named = true;
        let sessions = self.media.sessions().iter();
        self.apps = sessions
            .map(|session| {
                let app = AppIdentity::AppId(session.app_id().to_owned());
                Player {
                    session: session.id(),
                    name: source::name(session.app_id()),
                    tile: self.icons.resolve(&app, PLAYER_TILE, self.scale),
                }
            })
            .collect();
        self.mark = self.media.current().map(|session| {
            let app = AppIdentity::AppId(session.app_id().to_owned());
            let tile = self.icons.resolve(&app, APP_MARK, self.scale);
            (source::name(session.app_id()), tile)
        });
    }

    /// Starts and stops the sources as the pages on screen want them, on a
    /// display with this scale. Returns whether the panel has to be drawn
    /// again.
    pub fn follow(&mut self, wants: Wants, scale: f32, calls: &dyn Calls, now_ms: u64) -> bool {
        let mut changed = false;
        // While nothing is on screen no icon is worth looking up.
        if wants != Wants::NONE && (!self.named || self.scale != scale) {
            self.scale = scale;
            self.name_apps();
            changed = true;
        }
        let shows = wants.has(Want::Players);
        let showed = self.wants.has(Want::Players);
        self.wants = wants;
        if shows != showed {
            self.players.set_timeline_events(shows);
            self.live.forget_window();
            self.output.read_name(shows);
            changed = true;
        }
        if shows {
            changed |= self.live.follow(self.media.current(), calls);
            changed |= self.live.start_asked(self.lang);
        } else {
            self.live.stop();
        }
        changed |= self.follow_artwork();
        changed |= self.follow_sound(now_ms);
        let over = |trouble: &Trouble| trouble.until_ms <= now_ms;
        if self.trouble.as_ref().is_some_and(over) {
            self.trouble = None;
            changed = true;
        }
        changed
    }

    fn follow_artwork(&mut self) -> bool {
        let wanted = self.wants.has(Want::Artwork);
        let had = self.artwork.wanted();
        let current = self.media.current();
        let id = current.and_then(|session| session.track().artwork);
        // Nobody asks for a new picture, but the old one may still show:
        // never with another track.
        let id = id.filter(|id| wanted || had == Some(*id));
        if self.artwork.want(id)
            && let (Some(session), Some(id)) = (current, id)
        {
            self.players.request_artwork(session.id(), id);
        }
        had != id
    }

    /// Listens for as many bars as are on screen, or not at all.
    fn follow_sound(&mut self, now_ms: u64) -> bool {
        let bands = if self.wants.has(Want::Spectrum) {
            Some(SPECTRUM_BANDS)
        } else if self.wants.has(Want::Waveform) {
            Some(WAVE_BANDS)
        } else {
            None
        };
        match self.ear.follow(bands, self.lang, &self.teller) {
            Ok(changed) => changed,
            Err(sentence) => {
                self.say(sentence, now_ms);
                true
            }
        }
    }

    /// Puts the models of media in `models`.
    pub fn lend<'a>(&'a self, models: &mut Models<'a>) {
        models.media = Some(&self.media);
        models.artwork = self.artwork.picture();
        models.media_app = self.mark.as_ref().map(|(name, tile)| AppMark {
            name,
            tile,
            go: false,
        });
        models.waveform = self.ear.levels();
        models.sound = self.output.level;
        let trouble = self
            .trouble
            .as_ref()
            .map(|trouble| trouble.sentence.as_str());
        models.around = Around {
            players: &self.apps,
            output: self.output.name.as_deref(),
            trouble: self
                .blind
                .as_ref()
                .map(|(_, said)| said.as_str())
                .or(trouble),
            blind: self.blind.is_some(),
            live: self.live.lend(),
        };
    }

    /// Lays the live picture where the frame that was just drawn has room
    /// for it. Returns whether the panel has to be drawn again.
    pub fn settle_live(&mut self, seat: Option<Seat>) -> bool {
        self.live.settle(seat, self.lang)
    }

    /// When to call [`MediaPart::follow`] though nothing happens.
    pub fn due(&self) -> Option<u64> {
        self.trouble.as_ref().map(|trouble| trouble.until_ms)
    }

    /// The session that plays, for whoever decides what the small notch
    /// is about.
    pub fn current(&self) -> Option<&Session> {
        self.media.current()
    }

    /// The sound of the PC, for what is not about what plays.
    pub fn sound(&mut self) -> &mut dyn Sound {
        self.output.port.as_mut()
    }

    /// The panel is gone from the screen: ends everything that is only
    /// for looking at, and lets go of the pictures.
    pub fn release(&mut self) {
        self.media.cancel_scrub();
        self.live.release();
        self.ear.stop();
        self.artwork.want(None);
        self.icons.release();
        self.apps.clear();
        self.mark = None;
        self.named = false;
        self.trouble = None;
        if self.wants.has(Want::Players) {
            self.players.set_timeline_events(false);
        }
        self.wants = Wants::NONE;
    }

    /// The app ends.
    pub fn stop(&mut self) {
        self.release();
        self.players.stop();
        self.output.port.stop_watching();
    }
}
