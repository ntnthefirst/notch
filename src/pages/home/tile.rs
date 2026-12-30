//! The right zone of the home page: one tile about the thing that
//! matters most right now, after the music, which has a zone of its own.

use super::super::context::Context;
use super::super::effect::{Effect, Link, Reply};
use super::super::format;
use super::super::layout::{Row, stack};
use super::super::page::PageId;
use super::super::smart::{Meeting, Showing};
use super::super::text;
use super::super::tray::model::Finished;
use super::HOME;
use crate::ai::hub::QuestionView;
use crate::calendar::date::Span;
use crate::calendar::join;
use crate::calls::{Call, WindowId};
use crate::focus::Phase;
use crate::geometry::{Rect, Size};
use crate::icons::{Icon, Style};
use crate::render::Result;
use crate::render::text::TextAlign;
use crate::strings::Text;
use crate::theme::TextStyle;
use crate::theme::clock::{MINUTE_MS, SECOND_MS};
use crate::theme::home::{TILE_FIGURE_GAP, TILE_ICON_GAP, TILE_LABEL_GAP, TILE_LINES, TILE_MARK};
use crate::theme::kit::{CONTROL, SPACE};
use crate::theme::typography::{BODY, CAPTION, DISPLAY, HEADLINE, TITLE};
use crate::ui::{Button, Id, Label, Role, Rolling, Tone, Ui};

pub(super) const TILE: Id = HOME.child("tile");
const LABEL: Id = TILE.child("label");
pub(super) const FIGURE: Id = TILE.child("figure");
const RING: Id = TILE.child("ring");
pub(super) const ACTION: Id = TILE.child("action");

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
                    let (top, button) = button_place(ui, zone, label)?;
                    let mut look = Button::new(label).detail(detail);
                    if *primary {
                        look = look.primary();
                    }
                    ui.button(ACTION, button, look)?;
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
        if id != ACTION {
            return false;
        }
        match content(cx, showing).action {
            Some((.., Act::Ai)) => reply.ask(Effect::GoTo(PageId::Ai)),
            Some((.., Act::Join(link))) => reply.ask(Effect::OpenLink(link)),
            Some((.., Act::Return(window))) => reply.ask(Effect::ShowApp(window)),
            Some((.., Act::Show(page))) => reply.ask(Effect::GoTo(page)),
            None => {}
        }
        true
    }
}

/// The place of the button along the bottom of `zone`, as wide as its
/// label asks, and what is left above.
fn button_place(ui: &Ui<'_>, zone: Rect, label: &str) -> Result<(Rect, Rect)> {
    let (top, row) = zone.split_bottom(CONTROL, SPACE);
    let width = ui.button_width(label)?.min(zone.width());
    Ok((top, Rect::new(row.left(), row.top(), width, row.height())))
}

/// Label, figure and lines from the top of `area`. When they do not all
/// fit, the small print goes first, then the label, then the name.
fn draw_words(ui: &mut Ui<'_>, area: Rect, content: &Content, figure: &Rolling) -> Result<()> {
    let styles = [DISPLAY, HEADLINE, TITLE, BODY].map(|style| text::name(ui, style).tabular());
    let style = text::fitting(ui, &content.figure, styles, area.width())?;
    let figure_line = text::line(ui, style);
    let mut lines = [Row::NONE, Row::NONE];
    let mut counts = [0, 0];
    for (index, line) in content.lines.iter().enumerate() {
        if let Some((words, is_name)) = line {
            let (style, _) = line_look(ui, *is_name);
            let rank = if *is_name { 2 } else { 4 };
            // A long name is cut to the lines there are, not left out.
            let line = text::line(ui, style);
            let room = area.height() - figure_line - TILE_FIGURE_GAP;
            let most = (room / line).floor().clamp(1.0, TILE_LINES as f32) as u32;
            counts[index] = text::lines(ui, words, style, area.width(), most)?;
            let height = counts[index] as f32 * line;
            let gap = if index == 0 { TILE_FIGURE_GAP } else { 0.0 };
            lines[index] = Row::new(height, gap, rank);
        }
    }
    let label = Row::new(
        text::line(ui, text::frame(ui, CAPTION)).max(TILE_MARK),
        0.0,
        3,
    );
    let figure_row = Row::new(figure_line, TILE_LABEL_GAP, 0);
    let [label, number, first, second] = stack(area, [label, figure_row, lines[0], lines[1]]);
    if let Some(rect) = label {
        draw_label(ui, rect, content)?;
    }
    if let Some(rect) = number {
        ui.number(FIGURE, rect, figure, style, Tone::Primary, TextAlign::Start)?;
    }
    for (index, rect) in [first, second].into_iter().enumerate() {
        let (Some(rect), Some((words, is_name))) = (rect, &content.lines[index]) else {
            continue;
        };
        let (style, tone) = line_look(ui, *is_name);
        let label = Label::new(words)
            .style(style)
            .tone(tone)
            .lines(counts[index])
            .id(TILE.child("line").item(index as u64));
        ui.label(rect, label)?;
    }
    Ok(())
}

/// How a text under the figure is set: the name of the thing, or small
/// print about it.
fn line_look(ui: &Ui<'_>, is_name: bool) -> (TextStyle, Tone) {
    if is_name {
        (text::name(ui, BODY), Tone::Primary)
    } else {
        (text::name(ui, CAPTION), Tone::Secondary)
    }
}

/// The line that says what the tile is about: a small mark and a word.
fn draw_label(ui: &mut Ui<'_>, rect: Rect, content: &Content) -> Result<()> {
    let (mark, words) = rect.split_left(TILE_MARK, TILE_ICON_GAP);
    let square = mark.centered(Size::new(TILE_MARK, TILE_MARK));
    match content.mark {
        Mark::Icon(icon, style, tone) => ui.icon(square, icon, style, tone)?,
        Mark::Ring(done) => ui.progress_ring(RING, square, content.label, Some(done))?,
    }
    let label = Label::new(content.label)
        .style(text::frame(ui, CAPTION))
        .tone(Tone::Secondary)
        .id(LABEL);
    ui.label(words, label)?;
    Ok(())
}
