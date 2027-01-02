//! Draws the small notch: one thing at its start, one at its end, and
//! between them a few words when there is room.

use super::super::context::{Context, Sound};
use super::super::format;
use super::super::shared::{ARTWORK, Place};
use super::super::smart::{Meeting, Showing};
use super::super::text;
use super::super::tray::model::Finished;
use super::{NOTCH, notice, reminder};
use crate::ai::hub::QuestionView;
use crate::calls::Call;
use crate::focus::Phase;
use crate::geometry::{Rect, Size};
use crate::icons::{Icon, Style};
use crate::media::Session as MediaSession;
use crate::render::Result;
use crate::strings::Text;
use crate::theme::TextStyle;
use crate::theme::clock::{MINUTE_MS, SECOND_MS};
use crate::theme::media::{WAVE_BANDS, WAVE_EDGE_DIP};
use crate::theme::small::{
    ART_RADIUS, GAP, ICON, MIDDLE_MIN, PAD, RING, SECONDS_FROM_MS, SLOT, TEXT_LINE_MAX,
    VOLUME_LOUD, WAVE_BAR, WAVE_GAP, WAVE_HEIGHT, WAVE_LIT, WAVE_REST,
};
use crate::theme::typography::CAPTION;
use crate::ui::layout::Insets;
use crate::ui::{Id, Image, Label, Role, Tone, Ui};

pub(super) const DATE: Id = NOTCH.child("date");
pub(super) const TIME: Id = NOTCH.child("time");
pub(super) const WORDS: Id = NOTCH.child("words");
pub(super) const FIGURE: Id = NOTCH.child("figure");
pub(super) const RING_ID: Id = NOTCH.child("ring");
pub(super) const WAVE: Id = NOTCH.child("wave");
pub(super) const LEVEL: Id = NOTCH.child("level");

/// The style of everything written on the notch: it grows with the text
/// size setting as far as the notch has room.
pub(super) fn style(ui: &Ui<'_>) -> TextStyle {
    text::capped(ui, CAPTION, TEXT_LINE_MAX)
}

/// The square at the start of `inner` and what lies beyond it.
pub(super) fn slot(inner: Rect) -> (Rect, Rect) {
    let (lead, rest) = inner.split_left(SLOT, GAP);
    (lead.centered(Size::new(SLOT, SLOT)), rest)
}

/// Writes `figure` against the end of `rest`, in full, and returns what
/// is left before it.
pub(super) fn trailing(
    ui: &mut Ui<'_>,
    rest: Rect,
    id: Id,
    figure: &str,
    tone: Tone,
) -> Result<Rect> {
    let style = style(ui).strong().tabular();
    let width = text::width(ui, figure, style)?.min(rest.width());
    let (left, rect) = rest.split_right(width, GAP);
    let label = Label::new(figure).style(style).tone(tone).trailing().id(id);
    ui.label(rect, label)?;
    Ok(left)
}

/// Writes `words` at the start of `rect`. With `whole`, they show in
/// full or not at all; otherwise they may end in an ellipsis.
pub(super) fn words(
    ui: &mut Ui<'_>,
    rect: Rect,
    id: Id,
    words: &str,
    tone: Tone,
    whole: bool,
) -> Result<()> {
    let style = style(ui);
    let fits = !whole || text::width(ui, words, style)? <= rect.width();
    if words.is_empty() || rect.width() < MIDDLE_MIN || !fits {
        return Ok(());
    }
    ui.label(rect, Label::new(words).style(style).tone(tone).id(id))?;
    Ok(())
}

/// An icon in the middle of the slot.
pub(super) fn mark(ui: &Ui<'_>, lead: Rect, icon: Icon, style: Style, tone: Tone) -> Result<()> {
    ui.icon(lead.centered(Size::new(ICON, ICON)), icon, style, tone)
}

/// Draws the small notch in `place`: what `showing` is, unless there is a
/// reminder or a notice, or the volume while the user is changing it.
pub(in super::super) fn draw(
    ui: &mut Ui<'_>,
    place: &mut Place<'_>,
    cx: &Context<'_>,
    showing: Showing<'_>,
    echo: Option<Sound>,
) -> Result<()> {
    let body = place.area();
    ui.record(NOTCH, Role::Button, body)
        .name(Text::SmallOpen.get(cx.lang));
    let inner = body.inset(Insets::symmetric(PAD, 0.0));
    if let Some(sound) = echo {
        return volume(ui, inner, cx, sound);
    }
    if let Some(reminder) = cx.models.reminder {
        return reminder::draw(ui, body, cx, reminder);
    }
    if let Some(notice) = cx.models.notice {
        return notice::draw(ui, body, cx, notice);
    }
    match showing {
        Showing::Question(question) => asked(ui, inner, cx, question),
        Showing::Clock => clock(ui, inner, cx),
        Showing::Music(session) => music(ui, place, inner, cx, session),
        Showing::Call(call) => in_call(ui, inner, cx, call),
        Showing::Focus(session) => {
            let now = cx.now_ms();
            let (left, done) = (session.remaining_ms(now), session.progress(now));
            countdown(ui, inner, cx, left, done, Text::PageFocus, true)
        }
        Showing::Timer(timer) => {
            let now = cx.now_ms();
            let running = timer.phase(now) == Phase::Running;
            let (left, done) = (timer.remaining_ms(now), timer.progress(now));
            countdown(ui, inner, cx, left, done, Text::TileTimer, running)
        }
        Showing::Meeting(meeting) => coming_up(ui, inner, cx, meeting),
        Showing::Job(job) => finished(ui, inner, cx, job),
        // Those come as a notice, which was drawn already.
        Showing::Offers(_) => Ok(()),
    }
}

/// A tool waits: a mark, who and where, and the word.
fn asked(ui: &mut Ui<'_>, inner: Rect, cx: &Context<'_>, question: &QuestionView) -> Result<()> {
    let (lead, rest) = slot(inner);
    mark(ui, lead, Icon::Waiting, Style::Outline, Tone::Warning)?;
    let word = Text::AiQuestion.get(cx.lang);
    let left = trailing(ui, rest, FIGURE, word, Tone::Warning)?;
    words(ui, left, WORDS, &question.project, Tone::Secondary, false)
}

/// The quiet state: the day at the start, the time at the end.
fn clock(ui: &mut Ui<'_>, inner: Rect, cx: &Context<'_>) -> Result<()> {
    let now = cx.wall.local;
    let time = format::clock(cx.regional, now.time());
    let left = trailing(ui, inner, TIME, &time, Tone::Secondary)?;
    let date = format::date_short(cx.lang, cx.regional, now.date());
    words(ui, left, DATE, &date, Tone::Tertiary, true)?;
    ui.wake_at(cx.next_tick(MINUTE_MS));
    Ok(())
}

fn music(
    ui: &mut Ui<'_>,
    place: &mut Place<'_>,
    inner: Rect,
    cx: &Context<'_>,
    session: &MediaSession,
) -> Result<()> {
    let (lead, rest) = slot(inner);
    let track = session.track();
    let title = if track.title.is_empty() {
        Text::MediaUntitled.get(cx.lang)
    } else {
        track.title.as_str()
    };
    let image = Image::new(title, cx.models.artwork)
        .radius(ART_RADIUS)
        .fallback(Icon::Music);
    place.picture(ui, ARTWORK, lead, image, None)?;
    let width = WAVE_BANDS as f32 * (WAVE_BAR + WAVE_GAP) - WAVE_GAP;
    let (_, bars) = rest.split_right(width, GAP);
    let bars = bars.centered(Size::new(width, WAVE_HEIGHT));
    let playing = session.is_playing();
    let name = if playing {
        Text::MediaNowPlaying
    } else {
        Text::TilePaused
    };
    ui.record(WAVE, Role::Image, bars).name(name.get(cx.lang));
    let levels = cx.models.waveform.filter(|_| playing);
    wave(ui, bars, levels);
    Ok(())
}

/// The bars of the waveform, each around the middle of `rect`. Without
/// levels they settle to rest: a row of dots.
fn wave(ui: &mut Ui<'_>, rect: Rect, levels: Option<&[f32]>) {
    let mut bars = [0.0_f32; WAVE_BANDS];
    for (bar, level) in bars.iter_mut().zip(levels.unwrap_or(&[])) {
        *bar = if level.is_nan() {
            0.0
        } else {
            level.clamp(0.0, 1.0)
        };
    }
    ui.glide(WAVE, &mut bars);
    let palette = ui.palette();
    // The colour comes and goes with the movement, not in one step.
    let loud = bars.iter().fold(0.0_f32, |most, level| most.max(*level));
    let lit = if levels.is_some() { 1.0 } else { 0.0 };
    let lit = f32::max(lit, loud * WAVE_LIT);
    let color = palette.text_tertiary.mix(palette.text, lit);
    let middle = (WAVE_BANDS - 1) as f32 / 2.0;
    for (band, level) in bars.into_iter().enumerate() {
        let from_middle = (band as f32 - middle).abs() / middle;
        let level = level * (1.0 - WAVE_EDGE_DIP * from_middle);
        let height = WAVE_REST + level * (WAVE_HEIGHT - WAVE_REST);
        let left = rect.left() + band as f32 * (WAVE_BAR + WAVE_GAP);
        let bar = Rect::new(left, rect.center().y - height / 2.0, WAVE_BAR, height);
        ui.painter()
            .fill_rounded(ui.snap_rect(bar), WAVE_BAR / 2.0, color);
    }
}

fn in_call(ui: &mut Ui<'_>, inner: Rect, cx: &Context<'_>, call: &Call) -> Result<()> {
    let (lead, rest) = slot(inner);
    mark(ui, lead, Icon::Call, Style::Filled, Tone::Positive)?;
    let lasted = format::elapsed(cx.wall.unix_ms.saturating_sub(call.since_unix_ms));
    let left = trailing(ui, rest, FIGURE, &lasted, Tone::Primary)?;
    words(ui, left, WORDS, call.app.name(), Tone::Secondary, false)?;
    ui.wake_at(cx.next_tick(SECOND_MS));
    Ok(())
}

/// A focus session or a timer: a ring that closes, and the time left.
fn countdown(
    ui: &mut Ui<'_>,
    inner: Rect,
    cx: &Context<'_>,
    left_ms: u64,
    done: f32,
    name: Text,
    running: bool,
) -> Result<()> {
    let (lead, rest) = slot(inner);
    let ring = lead.centered(Size::new(RING, RING));
    ui.progress_ring(RING_ID, ring, name.get(cx.lang), Some(done))?;
    let to_the_second = left_ms <= SECONDS_FROM_MS;
    let figure = if to_the_second {
        format::remaining(left_ms)
    } else {
        format::remaining_minutes(cx.lang, left_ms)
    };
    let tone = if running {
        Tone::Primary
    } else {
        Tone::Secondary
    };
    let left = trailing(ui, rest, FIGURE, &figure, tone)?;
    if !running {
        words(
            ui,
            left,
            WORDS,
            Text::TilePaused.get(cx.lang),
            Tone::Tertiary,
            true,
        )?;
    } else if left_ms > 0 {
        // The figure changes when the time left crosses a whole second
        // or a whole minute.
        let step = if to_the_second { SECOND_MS } else { MINUTE_MS };
        let wait = (left_ms - 1) % step + 1;
        ui.wake_at(cx.env.now + wait as f64 / SECOND_MS as f64);
    }
    Ok(())
}

fn coming_up(ui: &mut Ui<'_>, inner: Rect, cx: &Context<'_>, meeting: Meeting<'_>) -> Result<()> {
    let (lead, rest) = slot(inner);
    mark(ui, lead, Icon::Calendar, Style::Outline, Tone::Accent)?;
    let left_ms = u64::try_from(meeting.starts_in_ms).unwrap_or(0);
    // The minutes alone: beside a calendar they say enough, and the name
    // needs the room.
    let figure = if left_ms > 0 {
        format::remaining_minutes(cx.lang, left_ms)
    } else {
        Text::TimeNow.get(cx.lang).to_owned()
    };
    let left = trailing(ui, rest, FIGURE, &figure, Tone::Primary)?;
    let title = meeting.entry.event.summary.as_str();
    words(ui, left, WORDS, title, Tone::Secondary, false)?;
    if left_ms > 0 {
        // Rounded up, so it changes when the time left crosses a whole
        // minute.
        let wait = (left_ms - 1) % MINUTE_MS + 1;
        ui.wake_at(cx.env.now + wait as f64 / SECOND_MS as f64);
    }
    Ok(())
}

/// A conversion that has ended: whether it worked, and what it was about.
fn finished(ui: &mut Ui<'_>, inner: Rect, cx: &Context<'_>, job: Finished<'_>) -> Result<()> {
    let (lead, rest) = slot(inner);
    let (icon, tone) = if job.failed {
        (Icon::Warning, Tone::Warning)
    } else {
        (Icon::Check, Tone::Positive)
    };
    mark(ui, lead, icon, Style::Outline, tone)?;
    let word = if job.failed {
        Text::JobFailed
    } else {
        Text::ConvertDone
    };
    let left = trailing(ui, rest, FIGURE, word.get(cx.lang), Tone::Primary)?;
    if job.files > 1 {
        let count = format::file_count(cx.lang, job.files);
        return words(ui, left, WORDS, &count, Tone::Secondary, false);
    }
    words(ui, left, WORDS, job.name, Tone::Secondary, false)
}

/// The volume, while the user is changing it: a speaker, a bar that
/// fills, and the figure.
fn volume(ui: &mut Ui<'_>, inner: Rect, cx: &Context<'_>, sound: Sound) -> Result<()> {
    let (lead, rest) = slot(inner);
    let icon = if sound.muted {
        Icon::VolumeMute
    } else if sound.volume <= 0.0 {
        Icon::VolumeNone
    } else if sound.volume < VOLUME_LOUD {
        Icon::VolumeLow
    } else {
        Icon::VolumeHigh
    };
    let tone = if sound.muted {
        Tone::Tertiary
    } else {
        Tone::Primary
    };
    mark(ui, lead, icon, Style::Filled, tone)?;
    let percent = format!("{}%", (sound.volume * 100.0).round() as u32);
    let left = trailing(ui, rest, FIGURE, &percent, tone)?;
    let shown = if sound.muted { 0.0 } else { sound.volume };
    ui.progress_bar(LEVEL, left, Text::SmallVolume.get(cx.lang), Some(shown))
}
