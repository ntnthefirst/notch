//! What the tile says about each kind of thing, and what its button does.

use super::super::super::context::Context;
use super::super::super::effect::Link;
use super::super::super::format;
use super::super::super::notice::{ForApp, is_muted};
use super::super::super::page::PageId;
use super::super::super::small;
use super::super::super::smart::{Meeting, Showing};
use super::super::super::tray::model::Finished;
use super::super::card::Mark;
use crate::ai::hub::QuestionView;
use crate::calendar::date::Span;
use crate::calendar::join;
use crate::calls::{Call, WindowId};
use crate::focus::Phase;
use crate::icons::{Icon, Style};
use crate::smart::context::Offer;
use crate::strings::Text;
use crate::theme::clock::{MINUTE_MS, SECOND_MS};
use crate::ui::Tone;

/// What the button of the tile does.
pub(super) enum Act {
    /// Turns to the page where the question is answered.
    Ai,
    Join(Link),
    Return(WindowId),
    Show(PageId),
    Offer(Offer),
}

/// Everything the tile says about one thing.
pub(super) struct Content {
    /// Told apart from the figure of another kind of thing: a figure
    /// only rolls into a figure of the same kind.
    pub(super) kind: u8,
    pub(super) mark: Mark,
    pub(super) label: &'static str,
    /// The one large figure.
    pub(super) figure: String,
    /// Up to two lines under it: the words, and whether they are the
    /// name of the thing or small print about it.
    pub(super) lines: [Option<(String, bool)>; 2],
    /// The button: its label, its tooltip, whether it is what the user
    /// most likely came for, and what it does.
    pub(super) action: Option<(&'static str, &'static str, bool, Act)>,
    /// A round button beside it, for the one other thing.
    pub(super) second: Option<Offer>,
    /// In how many milliseconds of the wall clock the figure changes.
    pub(super) tick_ms: u64,
}

fn clock(cx: &Context<'_>) -> Content {
    let now = cx.wall.local;
    Content {
        kind: 0,
        mark: Mark::Icon(Icon::Clock, Style::Outline, Tone::Tertiary),
        label: Text::TileToday.get(cx.lang),
        figure: format::clock(cx.regional, now.time()),
        lines: [
            Some((
                format::weekday_long(cx.lang, now.date().weekday()).to_owned(),
                false,
            )),
            Some((format::day_month(cx.lang, cx.regional, now.date()), false)),
        ],
        action: None,
        second: None,
        tick_ms: MINUTE_MS,
    }
}

fn meeting(cx: &Context<'_>, meeting: Meeting<'_>) -> Content {
    let lang = cx.lang;
    let entry = meeting.entry;
    let started = meeting.starts_in_ms <= 0;
    let label = if started {
        Text::TileMeetingStarted
    } else {
        Text::TileMeetingSoon
    };
    let start = format::clock(cx.regional, entry.local_start.time());
    let (kind, figure, mut small) = if started {
        let until = format::clock(cx.regional, entry.local_end.time());
        (5, start, format!("{} {until}", Text::TimeUntil.get(lang)))
    } else {
        let wait = u64::try_from(meeting.starts_in_ms).unwrap_or(0);
        (1, format::remaining_minutes(lang, wait), start)
    };
    let place = entry.event.location.trim();
    if !place.is_empty() {
        small = format!("{small} \u{b7} {place}");
    }
    let joinable = join::can_join(cx.wall.instant(), entry.start, entry.end);
    let action = join::find(entry.event).filter(|_| joinable).map(|link| {
        let service = link.service().label(lang);
        (
            Text::MeetingJoin.get(lang),
            service,
            true,
            Act::Join(Link::to_meeting(&link)),
        )
    });
    Content {
        kind,
        mark: Mark::Icon(Icon::Calendar, Style::Outline, Tone::Accent),
        label: label.get(lang),
        figure,
        lines: [
            Some((entry.event.summary.clone(), true)),
            Some((small, false)),
        ],
        action,
        second: None,
        tick_ms: MINUTE_MS,
    }
}

/// A question that waits: who asks and where. It is answered on its own
/// page, never here.
fn asked(cx: &Context<'_>, question: &QuestionView) -> Content {
    let lang = cx.lang;
    let left = cx
        .models
        .ai
        .map_or(0, |ai| ai.remaining_ms(question, cx.now_ms()));
    let tool = question
        .tool
        .map_or(Text::AiUnknownTool.get(lang), |t| t.name());
    Content {
        kind: 7,
        mark: Mark::Icon(Icon::Waiting, Style::Outline, Tone::Warning),
        label: Text::AiQuestion.get(lang),
        figure: format::remaining(left),
        lines: [
            Some((tool.to_owned(), true)),
            Some((question.project.clone(), false)),
        ],
        action: Some((Text::AiLook.get(lang), "", true, Act::Ai)),
        second: None,
        tick_ms: SECOND_MS,
    }
}

fn in_call(cx: &Context<'_>, call: &Call) -> Content {
    let lang = cx.lang;
    let camera = call
        .camera_on
        .then(|| (Text::TileCameraOn.get(lang).to_owned(), false));
    Content {
        kind: 2,
        mark: Mark::Icon(Icon::Call, Style::Filled, Tone::Positive),
        label: Text::TileCall.get(lang),
        figure: format::elapsed(cx.wall.unix_ms.saturating_sub(call.since_unix_ms)),
        lines: [Some((call.app.name().to_owned(), true)), camera],
        action: Some((
            Text::CallReturn.get(lang),
            "",
            false,
            Act::Return(call.window),
        )),
        second: None,
        tick_ms: SECOND_MS,
    }
}

/// A focus session or a timer: the time left, a ring that closes, and
/// the time on the wall at which it ends.
fn countdown(
    cx: &Context<'_>,
    kind: u8,
    label: Text,
    left_ms: u64,
    done: f32,
    phase: Phase,
) -> Content {
    let lang = cx.lang;
    let line = if phase == Phase::Paused {
        Text::TilePaused.get(lang).to_owned()
    } else {
        let seconds = i64::try_from(left_ms.div_ceil(SECOND_MS)).unwrap_or(i64::MAX);
        let ends = cx.wall.local.plus(Span::seconds(seconds));
        format!(
            "{} {}",
            Text::TimeUntil.get(lang),
            format::clock(cx.regional, ends.time())
        )
    };
    Content {
        kind,
        mark: Mark::Ring(done),
        label: label.get(lang),
        figure: format::remaining(left_ms),
        lines: [Some((line, false)), None],
        action: None,
        second: None,
        tick_ms: if phase == Phase::Running {
            SECOND_MS
        } else {
            0
        },
    }
}

/// A conversion that has ended. The button goes to the tray, where the
/// result is, or the reason why there is none.
fn finished(cx: &Context<'_>, job: Finished<'_>) -> Content {
    let lang = cx.lang;
    let (icon, tone, figure) = if job.failed {
        (Icon::Warning, Tone::Warning, Text::JobFailed)
    } else {
        (Icon::Check, Tone::Positive, Text::ConvertDone)
    };
    // Of several files the name of one says less than how many they are.
    let what = if job.files > 1 {
        format::file_count(lang, job.files)
    } else {
        job.name.to_owned()
    };
    Content {
        kind: 6,
        mark: Mark::Icon(icon, Style::Outline, tone),
        label: Text::ShelfConvert.get(lang),
        figure: figure.get(lang).to_owned(),
        lines: [Some((what, true)), None],
        action: Some((Text::JobShow.get(lang), "", false, Act::Show(PageId::Tray))),
        second: None,
        tick_ms: 0,
    }
}

/// What can be done for the app in front: its name, or how many files are
/// selected in it, and the buttons.
fn for_app(cx: &Context<'_>, app: ForApp<'_>) -> Content {
    let lang = cx.lang;
    let first = app.offers.first().copied();
    let figure = match first {
        Some(Offer::Convert) => format::file_count(lang, app.files),
        _ => app.name.to_owned(),
    };
    let (icon, _) = first.map_or((Icon::Apps, Text::TileForApp), |offer| {
        small::look(offer, cx)
    });
    Content {
        kind: 8,
        mark: Mark::Icon(icon, Style::Outline, Tone::Accent),
        label: Text::TileForApp.get(lang),
        figure,
        lines: [None, None],
        action: first.map(|offer| {
            let (_, full) = small::look(offer, cx);
            let short = match offer {
                Offer::MuteMicrophone if is_muted(cx) => Text::TileUnmute,
                Offer::MuteMicrophone => Text::TileMute,
                _ => full,
            };
            (short.get(lang), full.get(lang), true, Act::Offer(offer))
        }),
        second: app.offers.get(1).copied(),
        tick_ms: 0,
    }
}

/// What there is to say about what is `showing`.
pub(super) fn content(cx: &Context<'_>, showing: Showing<'_>) -> Content {
    let now = cx.now_ms();
    match showing {
        Showing::Question(question) => asked(cx, question),
        Showing::Meeting(coming) => meeting(cx, coming),
        Showing::Call(call) => in_call(cx, call),
        Showing::Focus(session) => {
            let (left, done) = (session.remaining_ms(now), session.progress(now));
            countdown(cx, 3, Text::PageFocus, left, done, session.phase(now))
        }
        Showing::Timer(timer) => {
            let (left, done) = (timer.remaining_ms(now), timer.progress(now));
            countdown(cx, 4, Text::TileTimer, left, done, timer.phase(now))
        }
        Showing::Job(job) => finished(cx, job),
        Showing::Offers(app) => for_app(cx, app),
        // The music has the left zone; the tile falls back to the time.
        Showing::Clock | Showing::Music(_) => clock(cx),
    }
}
