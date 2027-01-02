//! Everything the app lends the pages at one moment, from the sample
//! data. A scene or a test starts from the usual moment and switches on
//! what it is about.

mod focus_page;
mod lend;
mod reminder;
mod smart;
mod widgets_page;

use std::cell::Cell;
use std::sync::Arc;

use super::clip_world::ClipWorld;
use super::mail_world::MailWorld;
use super::notes_world::NotesWorld;
use super::tray_world::TrayWorld;
use crate::calendar::agenda::Plan;
use crate::calendar::date::{Span, Time};
use crate::calendar::entry;
use crate::calendar::event::{EventTime, ZoneRef};
use crate::calendar::sync::Failure;
use crate::calls::mirror::CameraError;
use crate::calls::{Call, OpenWindow, WindowId};
use crate::dev::sample::{Moment, State, calendar, calls, media};
use crate::focus::{Countdown, Session as FocusSession};
use crate::live_view::View;
use crate::media::{Controls, Playback, SessionId, Status, Update};
use crate::motion::Pace;
use crate::pages::ai::AiView;
use crate::pages::calendar::{Listed, Notice, Standing, Syncing};
use crate::pages::focus::{FocusBoard, SystemBoard};
use crate::pages::media::Live;
use crate::pages::{HomeModel, Sound, Wall};
use crate::platform::bitmap::Pixels;
use crate::platform::px::PxSize;
use crate::settings::home::{PLACES, Widget};
use crate::strings::Lang;
use crate::theme::Palette;
use crate::theme::clock::{MINUTE_MS, SECOND_MS};
use crate::theme::media_page::WAVE_BANDS as SPECTRUM;
use crate::theme::palette::DARK;
use crate::widgets::board::Board;
use reminder::Remembered;
use smart::{Fitting, Noticed};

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

thread_local! {
    /// The colours a new world has.
    static WORN: Cell<Palette> = const { Cell::new(DARK) };
}

/// Runs `draw` with every world that is made in it in the colours of
/// `palette`, for a scene that exists in the dark look already.
pub(super) fn wearing<T>(palette: Palette, draw: impl FnOnce() -> T) -> T {
    let before = WORN.replace(palette);
    let drawn = draw();
    WORN.set(before);
    drawn
}

pub struct World {
    pub lang: Lang,
    /// What the home page is lent from the settings.
    pub home: HomeModel,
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
    sync: Syncing,
    listed: Vec<Listed>,
    zone: ZoneRef,
    pub tray: Option<TrayWorld>,
    pub clipboard: Option<ClipWorld>,
    /// The notes, once they have been read.
    pub notes: Option<NotesWorld>,
    /// The mail, with an account.
    pub mail: Option<MailWorld>,
    /// There is a newer version of Notch.
    pub newer_version: bool,
    pub notifications: Option<super::notifications::Listed>,
    pub microphone: Option<bool>,
    /// The open windows: the player's, so its icons lead to it.
    pub windows: Vec<OpenWindow>,
    pub mirror: Option<Arc<Pixels>>,
    pub camera_trouble: Option<CameraError>,
    pub call_trouble: Option<crate::pages::calls::CallTrouble>,
    pub picture_trouble: Option<crate::live_view::NotShown>,
    pub widgets: Option<Board>,
    pub focus_board: Option<FocusBoard>,
    pub system: Option<SystemBoard>,
    pub ai: Option<AiView>,
    reminder: Option<Remembered>,
    noticed: Option<Noticed>,
    fitting: Option<Fitting>,
    covers: Vec<(u64, Arc<Pixels>)>,
}

/// The sample of a feature in a state it is known to have.
pub(super) fn known<T>(sample: Option<T>) -> T {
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
            home: HomeModel::default(),
            palette: WORN.get(),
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
            sync: Syncing::default(),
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
            clipboard: None,
            notes: None,
            mail: None,
            newer_version: false,
            notifications: None,
            microphone: Some(false),
            windows: vec![OpenWindow {
                id: WindowId(1),
                process: "Spotify.exe".to_owned(),
                title: "Spotify".to_owned(),
                class: String::new(),
            }],
            mirror: None,
            camera_trouble: None,
            call_trouble: None,
            picture_trouble: None,
            widgets: None,
            focus_board: None,
            system: None,
            ai: None,
            reminder: None,
            noticed: None,
            fitting: None,
            covers: Vec::new(),
        }
    }

    /// Four minutes before a meeting that can be joined.
    pub fn before_meeting(lang: Lang) -> Self {
        Self::new(lang).at(0)
    }

    /// Has the home page show these widgets, always in their place.
    #[must_use]
    pub fn with_fixed(mut self, widgets: [Widget; PLACES]) -> Self {
        self.home.fixed = Some(widgets);
        self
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
        self.sync = Syncing {
            busy: state == State::Waiting,
            updated: (state != State::Waiting)
                .then(|| Time::new(10, 40, 0))
                .flatten(),
        };
        let failure = self.calendar.feeds.iter().find_map(|feed| feed.failure);
        self.calendars = match state {
            State::Empty => Calendars::None,
            _ => Calendars::Ready(failure),
        };
        self
    }

    /// To-dos on top of the calendar: one still open from last week, one
    /// for today and one that is done, and some on the days to come.
    #[must_use]
    pub fn with_todos(mut self) -> Self {
        let context = Moment::entry_context();
        let mut store = self.calendar.store.clone();
        let lines = match self.lang {
            Lang::Nl => TODOS_NL,
            Lang::En => TODOS_EN,
        };
        for (line, day) in lines.into_iter().zip(TODO_DAYS) {
            let mut draft = entry::read(line, &context).draft;
            let date = Moment::DATE.add_days(day);
            draft.time = EventTime::AllDay {
                start: date,
                end: date.add_days(1),
            };
            if let Ok(event) = store.create(draft) {
                let uid = event.uid.clone();
                if day == 0 && line.contains(TODO_DONE) {
                    // The list has room for it: the sample cannot fail.
                    let _ = store.tick(&uid);
                }
            }
        }
        self.calendar.store = store;
        self.plan = months(&self.calendar);
        self
    }

    #[must_use]
    pub fn with_mail(mut self, state: State) -> Self {
        self.mail = MailWorld::new(self.lang, state);
        self
    }

    #[must_use]
    pub fn with_notes(mut self, state: State) -> Self {
        self.notes = NotesWorld::new(self.lang, state);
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

    /// The bars of the sound as finely as the media page asks for them.
    #[must_use]
    pub fn with_spectrum(mut self) -> Self {
        if let Some(sample) = self.media.as_mut() {
            sample.levels = media::levels(SPECTRUM);
        }
        self
    }

    #[must_use]
    pub fn with_clipboard(mut self, clipboard: ClipWorld) -> Self {
        self.clipboard = Some(clipboard);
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
}

const TODOS_NL: [&str; 5] = [
    "taak band plakken",
    "taak kaas kopen",
    "taak planten water geven",
    "taak belasting doen",
    "taak cadeau voor Mila",
];
const TODOS_EN: [&str; 5] = [
    "todo fix the tyre",
    "todo buy cheese",
    "todo water the plants",
    "todo file taxes",
    "todo present for Mila",
];
/// The days of those, counted from the moment, and which of today's is done.
const TODO_DAYS: [i64; 5] = [-4, 0, 0, 2, 3];
const TODO_DONE: &str = "plant";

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
        writes: false,
    });
    listed.collect()
}

/// Minutes as the milliseconds [`World::at`] takes.
pub const fn minutes(count: i64) -> i64 {
    count * MINUTE_MS as i64
}
