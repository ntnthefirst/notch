//! The right zone of the home page: one tile about the thing that
//! matters most right now, after the music, which has a zone of its own.

use super::super::context::Context;
use super::super::effect::{Effect, Link, Reply};
use super::super::format;
use super::super::notice::{ForApp, SmartEffect, is_muted};
use super::super::page::PageId;
use super::super::small;
use super::super::smart::{Meeting, Showing};
use super::super::tray::model::Finished;
use super::HOME;
use crate::ai::hub::QuestionView;
use crate::calendar::date::Span;
use crate::calendar::join;
use crate::calls::{Call, WindowId};
use crate::focus::Phase;
use crate::geometry::Rect;
use crate::icons::{Icon, Style};
use crate::render::Result;
use crate::smart::context::Offer;
use crate::strings::Text;
use crate::theme::clock::{MINUTE_MS, SECOND_MS};
use crate::theme::kit::{CONTROL, SPACE};
use crate::ui::{Button, Id, Role, Rolling, Tone, Ui};
use words::{button_place, draw_words};

mod words;

pub(super) const TILE: Id = HOME.child("tile");
pub(super) const FIGURE: Id = TILE.child("figure");
pub(super) const ACTION: Id = TILE.child("action");
pub(super) const SECOND: Id = TILE.child("second");

/// What stands before the label of the tile.
#[derive(Clone, Copy)]
enum Mark {
    Icon(Icon, Style, Tone),
    /// A ring that is closed this far.
    Ring(f32),
}

/// What the button of the tile does.
enum Act {
    /// Turns to the page where the question is answered.
    Ai,
    Join(Link),
    Return(WindowId),
    Show(PageId),
    Offer(Offer),
}

/// Everything the tile says about one thing.
struct Content {
    /// Told apart from the figure of another kind of thing: a figure
    /// only rolls into a figure of the same kind.
    kind: u8,
    mark: Mark,
    label: &'static str,
    /// The one large figure.
    figure: String,
    /// Up to two lines under it: the words, and whether they are the
    /// name of the thing or small print about it.
    lines: [Option<(String, bool)>; 2],
    /// The button: its label, its tooltip, whether it is what the user
    /// most likely came for, and what it does.
    action: Option<(&'static str, &'static str, bool, Act)>,
    /// A round button beside it, for the one other thing.
    second: Option<Offer>,
    /// In how many milliseconds of the wall clock the figure changes.
    tick_ms: u64,
}

fn clock(cx: &Context<'_>) -> Content {
    let now = cx.wall.local;
    Content {
        kind: 0,
        mark: Mark::Icon(Icon::Clock, Style::Outline, Tone::Tertiary),
        label: Text::TileToday.get(cx.lang),
        figure: format::clock(now.time()),
        lines: [
            Some((
                format::weekday_long(cx.lang, now.date().weekday()).to_owned(),
                false,
            )),
            Some((format::day_month(cx.lang, now.date()), false)),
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
    let start = format::clock(entry.local_start.time());
    let (kind, figure, mut small) = if started {
        let until = format::clock(entry.local_end.time());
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
            format::clock(ends.time())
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

fn content(cx: &Context<'_>, showing: Showing<'_>) -> Content {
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

/// The tile, and the figure that rolls when it changes.
#[derive(Debug, Default)]
pub(super) struct Tile {
    figure: Option<(u8, Rolling)>,
}

impl Tile {
    /// The figure, rolling from what it showed when that was a figure
    /// about the same kind of thing.
    fn roll(&mut self, content: &Content, cx: &Context<'_>) -> &Rolling {
        match &mut self.figure {
            Some((kind, rolling)) if *kind == content.kind => {
                rolling.set(&content.figure, cx.env.now, cx.env.pace);
            }
            other => *other = Some((content.kind, Rolling::new(&content.figure))),
        }
        let (_, rolling) = self
            .figure
            .get_or_insert_with(|| (content.kind, Rolling::new("")));
        rolling
    }

    pub(super) fn draw(
        &mut self,
        ui: &mut Ui<'_>,
        zone: Rect,
        cx: &Context<'_>,
        showing: Showing<'_>,
    ) -> Result<()> {
        let content = content(cx, showing);
        let rolling = self.roll(&content, cx);
        if content.tick_ms > 0 {
            ui.wake_at(cx.next_tick(content.tick_ms));
        }
        ui.group(TILE, Role::Group, zone, content.label, |ui| {
            let top = match &content.action {
                Some((label, detail, primary, _)) => {
                    let beside = content.second.map_or(0.0, |_| CONTROL + SPACE);
                    let (top, button) = button_place(ui, zone, label, beside)?;
                    let mut look = Button::new(label).detail(detail);
                    if *primary {
                        look = look.primary();
                    }
                    ui.button(ACTION, button, look)?;
                    if let Some(offer) = content.second {
                        let (icon, label) = small::look(offer, cx);
                        let left = button.right() + SPACE;
                        let place = Rect::new(left, button.top(), CONTROL, button.height());
                        ui.icon_button(SECOND, place, Button::new(label.get(cx.lang)), icon)?;
                    }
                    top
                }
                None => zone,
            };
            draw_words(ui, top, &content, rolling)
        })
    }

    /// The button of the tile was used. Returns whether `id` is it.
    pub(super) fn act(
        id: Id,
        cx: &Context<'_>,
        showing: Showing<'_>,
        reply: &mut Reply<'_>,
    ) -> bool {
        if id != ACTION && id != SECOND {
            return false;
        }
        let content = content(cx, showing);
        if id == SECOND {
            let offer = content.second.map(SmartEffect::Offer);
            reply.asks(offer.map(Effect::Smart));
            return true;
        }
        match content.action {
            Some((.., Act::Ai)) => reply.ask(Effect::GoTo(PageId::Ai)),
            Some((.., Act::Join(link))) => reply.ask(Effect::OpenLink(link)),
            Some((.., Act::Return(window))) => reply.ask(Effect::ShowApp(window)),
            Some((.., Act::Offer(offer))) => reply.ask(Effect::Smart(SmartEffect::Offer(offer))),
            Some((.., Act::Show(page))) => reply.ask(Effect::GoTo(page)),
            None => {}
        }
        true
    }
}
