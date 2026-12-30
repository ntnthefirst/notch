//! Everything the app lends the pages at one moment, from the sample
//! data. A scene or a test starts from the usual moment and switches on
//! what it is about.

use std::sync::Arc;

use super::player;
use super::tray_world::TrayWorld;
use crate::appicons::{Tile, icon_pixels};
use crate::calendar::agenda::Plan;
use crate::calendar::date::Span;
use crate::calendar::event::ZoneRef;
use crate::calendar::sync::Failure;
use crate::calls::Call;
use crate::calls::mirror::CameraError;
use crate::dev::sample::{Moment, State, calendar, calls, focus, media, widgets};
use crate::focus::{Countdown, Session as FocusSession};
use crate::live_view::View;
use crate::media::{Controls, Playback, SessionId, Status, Update, source};
use crate::motion::Pace;
use crate::pages::calendar::{Listed, Notice, Planner, Standing};
use crate::pages::calls::CallsState;
use crate::pages::media::{Around, Live, Player};
use crate::pages::{AppMark, CalendarState, Context, Models, Sound, Wall};
use crate::platform::bitmap::Pixels;
use crate::platform::px::PxSize;
use crate::strings::Lang;
use crate::theme::Palette;
use crate::theme::clock::{MINUTE_MS, SECOND_MS};
use crate::theme::kit::CARET_BLINK;
use crate::theme::media_page::{PLAYER_TILE, WAVE_BANDS as SPECTRUM};
use crate::theme::pages::APP_MARK;
use crate::theme::palette::DARK;
use crate::ui::{Env, Picture};
use crate::widgets::board::{Board, Broken, Card};

/// The usual scene plays this long before the moment of the samples, when
/// no meeting is about to start yet.
const BEFORE_THE_MEETING: i64 = -12 * 60 * 1_000;

/// The session that plays, and the one with the long titles among those of
/// a busy evening.
const SONG: SessionId = SessionId(1);
const LONG_SONG: SessionId = SessionId(3);

/// How the calendars stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Calendars {
    None,
    Loading,
    Ready(Option<Failure>),
}

/// The live picture of a window.
#[derive(Clone, Debug, PartialEq)]
pub enum LiveSample {
    None,
    Offered,
    Shown(View),
    Failed(String),
}

impl LiveSample {
    /// The size of the window that shows.
    pub const SOURCE: PxSize = PxSize::new(1_600, 1_000);

    fn lend(&self) -> Live<'_> {
        match self {
            Self::None => Live::None,
            Self::Offered => Live::Offered,
            Self::Shown(view) => Live::Shown {
                view: *view,
                source: Self::SOURCE,
            },
            Self::Failed(sentence) => Live::Failed(sentence),
        }
    }
}

pub struct World {
    pub lang: Lang,
    pub palette: Palette,
    pub pace: Pace,
    /// Where the clocks stand, in milliseconds after the moment of the
    /// samples; negative before it.
    pub since_ms: i64,
    pub media: Option<media::Sample>,
    /// Whether the picture of what plays has come in.
    pub has_artwork: bool,
    pub sound: Option<Sound>,
    pub calendar: calendar::Sample,
    pub calendars: Calendars,
    pub call: Option<Call>,
    pub focus: Option<FocusSession>,
    pub timer: Option<Countdown>,
    /// What the output is called, when there is one.
    pub output: Option<String>,
    /// What went wrong just now, and whether that hides the players.
    pub trouble: Option<String>,
    pub blind: bool,
    pub live: LiveSample,
    /// What the calendar page has to tell for a moment.
    pub notice: Option<Notice<'static>>,
    /// The months around the moment, for the calendar page.
    plan: Plan,
    listed: Vec<Listed>,
    zone: ZoneRef,
    pub tray: Option<TrayWorld>,
    pub notifications: Option<super::notifications::Listed>,
    pub microphone: Option<bool>,
    pub mirror: Option<Arc<Pixels>>,
    pub camera_trouble: Option<CameraError>,
    pub call_trouble: Option<crate::pages::calls::CallTrouble>,
    pub picture_trouble: Option<crate::live_view::NotShown>,
    pub widgets: Option<Board>,
    covers: Vec<(u64, Arc<Pixels>)>,
}

/// The sample of a feature in a state it is known to have.
fn known<T>(sample: Option<T>) -> T {
    match sample {
        Some(sample) => sample,
        None => panic!("the samples have no such state"),
    }
}

impl World {
    /// A morning at work: music plays, one thing is going on and the next
    /// is a while off.
    pub fn new(lang: Lang) -> Self {
        Self::quiet(lang)
            .at(BEFORE_THE_MEETING)
            .with_media(State::Full)
            .with_calendar(State::Full)
    }

    /// The same morning with nothing going on at all, and nothing set up.
    pub fn quiet(lang: Lang) -> Self {
        let calendar = known(calendar::sample(State::Empty, lang));
        Self {
            lang,
            palette: DARK,
            pace: Pace::Full,
            since_ms: BEFORE_THE_MEETING,
            media: None,
            has_artwork: true,
            sound: Some(Sound {
                volume: 0.42,
                muted: false,
            }),
            plan: months(&calendar),
            listed: Vec::new(),
            zone: ZoneRef::Named(Moment::ZONE.to_owned()),
            notice: None,
            calendar,
            calendars: Calendars::None,
            call: None,
            focus: None,
            timer: None,
            output: Some("Boekenplank (Realtek Audio)".to_owned()),
            trouble: None,
            blind: false,
            live: LiveSample::None,
            tray: None,
            notifications: None,
            microphone: Some(false),
            mirror: None,
            camera_trouble: None,
            call_trouble: None,
            picture_trouble: None,
            widgets: None,
            covers: Vec::new(),
        }
    }

    /// Four minutes before a meeting that can be joined.
    pub fn before_meeting(lang: Lang) -> Self {
        Self::new(lang).at(0)
    }

    /// Puts the clocks this many milliseconds after the moment.
    #[must_use]
    pub fn at(mut self, since_ms: i64) -> Self {
        self.since_ms = since_ms;
        self
    }

    #[must_use]
    pub fn with_media(mut self, state: State) -> Self {
        let sample = known(media::sample(state, self.lang));
        let covers = sample.covers.iter();
        self.covers = covers
            .map(|(id, pixels)| (id.0, Arc::new(pixels.clone())))
            .collect();
        self.media = Some(sample);
        self
    }

    /// Titles, names and places that are far too long, four minutes
    /// before a meeting.
    pub fn long(lang: Lang) -> Self {
        let world = Self::before_meeting(lang)
            .with_media(State::Busy)
            .with_calendar(State::Busy);
        world
            .set_status(SONG, Status::Paused)
            .set_status(LONG_SONG, Status::Playing)
    }

    #[must_use]
    pub fn with_calendar(mut self, state: State) -> Self {
        self.calendar = known(calendar::sample(state, self.lang));
        self.plan = months(&self.calendar);
        self.listed = listed(&self.calendar);
        let failure = self.calendar.feeds.iter().find_map(|feed| feed.failure);
        self.calendars = match state {
            State::Empty => Calendars::None,
            _ => Calendars::Ready(failure),
        };
        self
    }

    /// A call, at the moment the samples are made for.
    #[must_use]
    pub fn with_call(mut self, state: State) -> Self {
        self.call = known(calls::sample(state, self.lang)).call;
        self
    }

    /// What the camera sees, for the mirror.
    #[must_use]
    pub fn with_mirror(mut self) -> Self {
        let sample = known(calls::sample(State::Full, self.lang));
        self.mirror = sample.camera.map(Arc::new);
        self
    }

    /// A focus session without its timer, going on or paused.
    #[must_use]
    pub fn with_focus(mut self, state: State) -> Self {
        self.focus = known(focus::sample(state, self.lang)).session;
        self
    }

    /// The timer for the tea, at the moment the samples are made for.
    #[must_use]
    pub fn with_timer(mut self, paused: bool) -> Self {
        self.timer = known(focus::sample(State::Full, self.lang)).timer;
        let now = Moment::unix_ms();
        if let Some(timer) = self.timer.as_mut().filter(|_| paused) {
            timer.pause(now);
        }
        self
    }

    /// The bars of the sound as finely as the media page asks for them.
    #[must_use]
    pub fn with_spectrum(mut self) -> Self {
        if let Some(sample) = self.media.as_mut() {
            sample.levels = media::levels(SPECTRUM);
        }
        self
    }

    #[must_use]
    pub fn with_tray(mut self, tray: TrayWorld) -> Self {
        self.tray = Some(tray);
        self
    }

    /// The widgets that ship with the app, and in a busy state two of the
    /// user's own. A failing source keeps what it had two hours ago.
    #[must_use]
    pub fn with_widgets(mut self, state: State) -> Self {
        let now = self.now_ms();
        self.widgets = Some(board(state, self.lang, now));
        self
    }

    /// The music as `status` has it, allowing only `controls`.
    #[must_use]
    pub fn with_playback(self, status: Status, controls: Controls) -> Self {
        self.play(SONG, |playback| Playback {
            status,
            controls,
            ..playback
        })
    }

    /// The music paused a moment ago, or playing.
    #[must_use]
    pub fn paused(self) -> Self {
        self.set_status(SONG, Status::Paused)
    }

    fn set_status(self, id: SessionId, status: Status) -> Self {
        self.play(id, |playback| Playback { status, ..playback })
    }

    fn play(mut self, id: SessionId, change: impl FnOnce(Playback) -> Playback) -> Self {
        // After everything the samples say has happened, wherever the
        // clocks stand.
        let now = self.now_ms().max(Moment::unix_ms());
        if let Some(sample) = self.media.as_mut() {
            let mut sessions = sample.media.sessions().iter();
            let found = sessions.find(|session| session.id() == id);
            let playback = found.map(|session| change(*session.playback()));
            if let Some(playback) = playback {
                let update = Update::Playback { id, playback };
                sample.media.apply(update, now);
            }
        }
        self
    }

    /// The time on the clock of the models, in milliseconds.
    pub fn now_ms(&self) -> u64 {
        Moment::unix_ms().saturating_add_signed(self.since_ms)
    }

    pub fn wall(&self) -> Wall {
        let second = i64::try_from(SECOND_MS).unwrap_or(1);
        Wall {
            unix_ms: self.now_ms(),
            local: Moment::LOCAL.plus(Span::seconds(self.since_ms.div_euclid(second))),
        }
    }

    /// Lets this many seconds go by.
    pub fn wait(&mut self, seconds: f64) {
        self.since_ms += (seconds * SECOND_MS as f64).round() as i64;
    }

    fn artwork(&self) -> Picture<'_> {
        let session = self
            .media
            .as_ref()
            .and_then(|sample| sample.media.current());
        let wanted = session.and_then(|session| session.track().artwork);
        let cover = wanted.and_then(|id| self.covers.iter().find(|(known, _)| *known == id.0));
        match cover {
            Some((_, pixels)) if self.has_artwork => Picture::Ready(pixels),
            Some(_) => Picture::Loading,
            None => Picture::Missing,
        }
    }

    /// The app behind every session, with the stand-in for its icon.
    fn players(&self, scale: f32) -> Vec<Player> {
        let sessions = self.media.iter().flat_map(|sample| sample.media.sessions());
        let tile = Tile::Icon(player::icon(icon_pixels(PLAYER_TILE, scale)));
        sessions
            .map(|session| Player {
                session: session.id(),
                name: source::name(session.app_id()),
                tile: tile.clone(),
            })
            .collect()
    }

    /// Lends the world to `draw` as the context of one frame.
    pub fn lend<T>(&self, scale: f32, draw: impl FnOnce(&Context<'_>) -> T) -> T {
        let agenda = self.calendar.agenda();
        let calendar = match self.calendars {
            Calendars::None => CalendarState::None,
            Calendars::Loading => CalendarState::Loading,
            Calendars::Ready(failure) => CalendarState::Ready {
                agenda: &agenda,
                failure,
            },
        };
        let months = self.plan.agenda();
        let tile = Tile::Icon(player::icon(icon_pixels(APP_MARK, scale)));
        let levels = self.media.as_ref().map(|sample| sample.levels.as_slice());
        let players = self.players(scale);
        let cx = Context {
            env: Env {
                scale,
                now: self.now_ms() as f64 / SECOND_MS as f64,
                pace: self.pace,
                palette: &self.palette,
                caret_blink: Some(CARET_BLINK),
            },
            lang: self.lang,
            wall: self.wall(),
            models: Models {
                media: self.media.as_ref().map(|sample| &sample.media),
                artwork: self.artwork(),
                media_app: self.media.as_ref().map(|_| AppMark {
                    name: "Spotify",
                    tile: &tile,
                }),
                waveform: levels,
                sound: self.sound,
                calendar,
                call: self.call.as_ref(),
                focus: self.focus.as_ref(),
                timer: self.timer.as_ref(),
                around: Around {
                    players: &players,
                    output: self.output.as_deref(),
                    trouble: self.trouble.as_deref(),
                    blind: self.blind,
                    live: self.live.lend(),
                },
                planner: (self.calendars != Calendars::Loading).then_some(Planner {
                    agenda: &months,
                    zone: &self.zone,
                    order: Moment::entry_context().order,
                    calendars: &self.listed,
                    notice: self.notice,
                }),
                tray: self.tray.as_ref().map(TrayWorld::lend),
                notifications: self.notifications.as_ref().map(|listed| listed.state()),
                calls: CallsState {
                    microphone: self.microphone,
                    mirror: self.mirror.as_ref(),
                    camera_trouble: self.camera_trouble,
                    trouble: self.call_trouble,
                    picture_trouble: self.picture_trouble,
                },
                widgets: self.widgets.as_ref(),
            },
        };
        draw(&cx)
    }
}

/// The first day the calendar page is lent, and how many: the months
/// around the moment.
const MONTHS_BEFORE: i32 = -3;
const DAYS: u32 = 210;

fn months(sample: &calendar::Sample) -> Plan {
    let first = Moment::DATE.first_of_month().add_months(MONTHS_BEFORE);
    let store = Arc::new(sample.store.clone());
    Plan::build(store, &sample.zones, Moment::ZONE, first, DAYS)
}

/// The calendars that were added, as their feeds stand.
fn listed(sample: &calendar::Sample) -> Vec<Listed> {
    let standing = |id: u32| {
        let feed = sample.feeds.iter().find(|feed| feed.calendar == id);
        match feed {
            Some(feed) if feed.state.busy => Standing::Loading,
            Some(feed) => feed.failure.map_or(Standing::Fresh, Standing::Failed),
            None => Standing::Fresh,
        }
    };
    let calendars = sample.store.subscriptions().iter();
    let listed = calendars.map(|calendar| Listed {
        id: calendar.id,
        name: calendar.name.clone(),
        colour: calendar.colour,
        standing: standing(calendar.id),
    });
    listed.collect()
}

/// How long ago a source that fails now last answered.
const ANSWERED_MS: u64 = 2 * 60 * MINUTE_MS;

fn board(state: State, lang: Lang, now_ms: u64) -> Board {
    let sample = known(widgets::sample(state, lang));
    let answered = known(widgets::sample(State::Full, lang));
    let mut board = Board::default();
    for (index, card) in sample.cards.into_iter().enumerate() {
        let mut shown = Card {
            data: card.data,
            ticks: card.ticks,
            trouble: card.problem,
            good_ms: Some(now_ms),
            ..Card::new(card.widget)
        };
        // The weather answered before it failed; the stars never have.
        if state == State::Failing && index == 0 {
            shown.data = answered.cards.first().and_then(|card| card.data.clone());
            shown.good_ms = Some(now_ms.saturating_sub(ANSWERED_MS));
        }
        board.cards.push(shown);
    }
    for skipped in sample.skipped {
        let (file, sentence) = skipped.split_once(": ").unwrap_or((&skipped, ""));
        board.broken.push(Broken {
            file: file.to_owned(),
            sentence: sentence.to_owned(),
        });
    }
    board
}

/// Minutes as the milliseconds [`World::at`] takes.
pub const fn minutes(count: i64) -> i64 {
    count * MINUTE_MS as i64
}
