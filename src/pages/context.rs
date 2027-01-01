//! What a page is lent for a frame: the conditions it is drawn under, the
//! time, the language, and the models of the app, read-only.

use super::calendar::{Planner, Reminder};
use super::calls::CallsState;
use super::clipboard::ClipModel;
use super::home::HomeModel;
use super::mail::MailModel;
use super::notes::NotesModel;
use super::notice::{ForApp, Notice};
use super::notifications::NotificationsState;
use super::tray::TrayModel;
use crate::pages::regional::Regional;
use crate::appicons::Tile;
use crate::calendar::agenda::Agenda;
use crate::calendar::date::{DateTime, Timestamp};
use crate::calendar::sync::Failure;
use crate::calls::Call;
use crate::calls::OpenWindow;
use crate::focus::{Countdown, Session as FocusSession};
use crate::media::Media;
use crate::pages::ai::AiView;
use crate::pages::focus::{FocusBoard, SystemBoard};
use crate::pages::media::Around;
use crate::strings::Lang;
use crate::theme::clock::SECOND_MS;
use crate::ui::{Env, Picture};
use crate::widgets::board::Board;

/// Everything a page reads while it draws and while it answers the user.
#[derive(Clone, Copy, Debug)]
pub struct Context<'a> {
    /// Display scale, pace, colours, and the time of this frame in
    /// seconds on the one clock of the app. The models that count in
    /// milliseconds were fed the same clock: see [`Context::now_ms`].
    pub env: Env<'a>,
    pub lang: Lang,
    /// How the user's region writes times, dates and temperatures.
    pub regional: Regional,
    /// The time on the wall, for clocks, dates and the calendar.
    pub wall: Wall,
    pub models: Models<'a>,
}

impl<'a> Context<'a> {
    /// The time of this frame on the clock of the app, in milliseconds:
    /// what the media and focus models take as `now_ms`.
    pub fn now_ms(&self) -> u64 {
        let ms = self.env.now * SECOND_MS as f64;
        if ms.is_finite() && ms > 0.0 {
            ms as u64
        } else {
            0
        }
    }

    /// The moment on the clock of the app at which the wall clock shows
    /// its next whole `step_ms`: the next second, the next minute. For
    /// `ui.wake_at`, so a clock is drawn again exactly when it changes.
    pub fn next_tick(&self, step_ms: u64) -> f64 {
        let step = step_ms.max(1);
        let left = step - self.wall.unix_ms % step;
        self.env.now + left as f64 / SECOND_MS as f64
    }

    /// The moment on the clock of the app at which the next day begins
    /// on the wall, for whatever shows which day it is.
    pub fn next_day(&self) -> f64 {
        let local = self.wall.local;
        let left = local
            .date()
            .add_days(1)
            .midnight()
            .since(local)
            .as_seconds();
        let into_second = (self.wall.unix_ms % SECOND_MS) as f64 / SECOND_MS as f64;
        self.env.now + left as f64 - into_second
    }
}

/// The time on the wall at a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wall {
    /// Milliseconds since 1970 in UTC.
    pub unix_ms: u64,
    /// What a clock and a calendar on the user's wall show.
    pub local: DateTime,
}

impl Wall {
    pub fn instant(&self) -> Timestamp {
        let seconds = self.unix_ms / SECOND_MS;
        Timestamp::from_unix_seconds(i64::try_from(seconds).unwrap_or(i64::MAX))
    }
}

/// The models of the app, as far as a page may look at them. Each is
/// there or not; a page draws its quiet state for what is missing. New
/// models are added here, at the end.
#[derive(Clone, Copy, Debug)]
pub struct Models<'a> {
    /// What other apps play.
    pub media: Option<&'a Media>,
    /// The picture of what the current session plays.
    pub artwork: Picture<'a>,
    /// The app that plays it, with its tile for a side of
    /// [`APP_MARK`](crate::theme::pages::APP_MARK).
    pub media_app: Option<AppMark<'a>>,
    /// The open windows, which say what icons of apps lead somewhere.
    pub windows: &'a [OpenWindow],
    /// The bars of the waveform, from 0 to 1, while sound is measured.
    pub waveform: Option<&'a [f32]>,
    /// The volume of the device that plays.
    pub sound: Option<Sound>,
    pub calendar: CalendarState<'a>,
    /// The call that is going on.
    pub call: Option<&'a Call>,
    /// The focus session that is going on.
    pub focus: Option<&'a FocusSession>,
    /// The countdown timer that runs.
    pub timer: Option<&'a Countdown>,
    /// What only the media page shows.
    pub around: Around<'a>,
    /// The calendars as the calendar page shows them; `None` until they
    /// have been read.
    pub planner: Option<Planner<'a>>,
    /// The kept files, the conversion and the phone. `None` while the
    /// list of files is still being read.
    pub tray: Option<TrayModel<'a>>,
    /// The clipboard history; `None` while the app does not have it.
    pub clipboard: Option<ClipModel<'a>>,
    /// The notes. `None` while they are being read.
    pub notes: Option<NotesModel<'a>>,
    /// The microphone and the camera, for the calls page.
    pub calls: CallsState<'a>,
    /// The notifications, once the app follows them.
    pub notifications: Option<NotificationsState<'a>>,
    /// The widgets, once the folder has been read.
    pub widgets: Option<&'a Board>,
    /// What the AI tools do and ask.
    pub ai: Option<&'a AiView>,
    /// What a focus session left behind: its summary and its last hint.
    pub focus_board: Option<&'a FocusBoard>,
    /// What the system view shows: screens, battery, apps and the quick
    /// actions.
    pub system: Option<&'a SystemBoard>,
    /// The reminder that asks for attention. It takes the small notch
    /// until the user or the app is done with it.
    pub reminder: Option<Reminder<'a>>,
    /// What the smart layer shows on the small notch, after a reminder.
    pub notice: Option<Notice<'a>>,
    /// What fits the app in front, for the tile of the home page.
    pub offers: Option<ForApp<'a>>,
    /// The folder of the widgets holds one, whether or not it was read.
    pub widgets_there: bool,
    /// There is a notification the notch would show. Known without
    /// following them.
    pub has_notifications: bool,
    /// What the user chose for the home page.
    pub home: HomeModel,
    /// The mail. `None` without an account.
    pub mail: Option<MailModel<'a>>,
    /// Whether there is a newer version of Notch, which the gear shows.
    pub newer_version: bool,
}

impl Default for Models<'_> {
    fn default() -> Self {
        Self {
            media: None,
            artwork: Picture::Missing,
            media_app: None,
            windows: &[],
            waveform: None,
            sound: None,
            calendar: CalendarState::None,
            call: None,
            focus: None,
            timer: None,
            around: Around::default(),
            planner: None,
            tray: None,
            clipboard: None,
            notes: None,
            calls: CallsState::default(),
            notifications: None,
            widgets: None,
            ai: None,
            focus_board: None,
            system: None,
            reminder: None,
            notice: None,
            offers: None,
            widgets_there: false,
            has_notifications: false,
            home: HomeModel::default(),
            mail: None,
            newer_version: false,
        }
    }
}

/// An app, as a page shows it: its name and the tile that stands for it.
/// The app resolves the tile with [`AppIcons`](crate::appicons::AppIcons)
/// before it lends it, for the side it is drawn at.
#[derive(Clone, Copy, Debug)]
pub struct AppMark<'a> {
    /// What the app is called, for a screen reader. On a mark that can be
    /// pressed it says where it leads.
    pub name: &'a str,
    pub tile: &'a Tile,
    /// The mark is a button that goes to the app.
    pub go: bool,
}

/// The volume of the device that plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sound {
    /// From 0 to 1.
    pub volume: f32,
    pub muted: bool,
}

/// How the calendars stand.
#[derive(Clone, Copy)]
pub enum CalendarState<'a> {
    /// No events of the user's own and no calendar subscribed to.
    None,
    /// The calendars are being fetched for the first time.
    Loading,
    Ready {
        agenda: &'a Agenda<'a>,
        /// Why the last refresh failed, while what is shown may be old.
        failure: Option<Failure>,
    },
}

/// Says which state it is and never what is in the calendar.
impl std::fmt::Debug for CalendarState<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::None => f.write_str("None"),
            Self::Loading => f.write_str("Loading"),
            Self::Ready { failure, .. } => f
                .debug_struct("Ready")
                .field("failure", failure)
                .finish_non_exhaustive(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::date::{Date, Time};

    fn context(now: f64, unix_ms: u64) -> Context<'static> {
        let local = Date::new(2025, 9, 24)
            .unwrap()
            .at(Time::new(14, 32, 0).unwrap());
        Context {
            env: Env::dark(1.0, now),
            lang: Lang::Nl,
            regional: Default::default(),
            wall: Wall { unix_ms, local },
            models: Models::default(),
        }
    }

    #[test]
    fn the_millisecond_clock_is_the_frame_clock() {
        assert_eq!(context(12.5, 0).now_ms(), 12_500);
        assert_eq!(context(-1.0, 0).now_ms(), 0);
        assert_eq!(context(f64::NAN, 0).now_ms(), 0);
    }

    #[test]
    fn the_next_tick_is_when_the_wall_clock_turns() {
        // Twenty seconds into a minute, forty to go.
        let cx = context(100.0, 1_000_040_000);
        assert_eq!(cx.next_tick(60_000), 140.0);
        // On the tick itself the next one is a whole step away.
        let cx = context(100.0, 1_000_020_000);
        assert_eq!(cx.next_tick(1_000), 101.0);
        let cx = context(100.0, 1_000_020_250);
        assert_eq!(cx.next_tick(1_000), 100.75);
    }

    #[test]
    fn the_next_day_begins_at_midnight_on_the_wall() {
        // At 14:32, a quarter into a second.
        let cx = context(100.0, 1_000_000_250);
        let to_midnight = f64::from(9 * 3_600 + 28 * 60);
        assert_eq!(cx.next_day(), 100.0 + to_midnight - 0.25);
    }

    #[test]
    fn the_wall_clock_gives_the_instant_for_the_calendar() {
        let cx = context(0.0, 1_758_717_120_999);
        assert_eq!(cx.wall.instant().unix_seconds(), 1_758_717_120);
    }

    #[test]
    fn a_calendar_never_shows_up_in_debug_output() {
        assert_eq!(format!("{:?}", CalendarState::Loading), "Loading");
    }
}
