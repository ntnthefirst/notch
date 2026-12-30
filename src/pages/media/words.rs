//! What plays, in words, with the buttons for the live picture beside
//! them, and the sentence about something that went wrong.

use super::super::context::Context;
use super::super::layout::{Row, stack};
use super::super::text;
use super::{Live, MEDIA, live, title_of};
use crate::geometry::{Rect, Size};
use crate::icons::{Icon, Style};
use crate::media::Session;
use crate::render::Result;
use crate::strings::Text;
use crate::theme::TextStyle;
use crate::theme::media_page::{NOTE_GAP, NOTE_MARK, TITLE_GAP, TITLE_LINES, WAVE_GAP, WAVE_MIN};
use crate::theme::typography::{BODY, CAPTION, HEADLINE, TITLE};
use crate::ui::{Id, Label, Role, Tone, Ui};

const TITLE_ID: Id = MEDIA.child("title");
const ARTIST: Id = MEDIA.child("artist");
const PROTECTED: Id = MEDIA.child("protected");
const TROUBLE: Id = MEDIA.child("trouble-line");

/// How the title is set: large when it fits on one line, otherwise a
/// step smaller over as many lines as there is room for.
fn title_style(ui: &Ui<'_>, title: &str, width: f32, room: f32) -> Result<(TextStyle, u32)> {
    let large = text::name(ui, HEADLINE);
    if text::line(ui, large) <= room && text::width(ui, title, large)? <= width {
        return Ok((large, 1));
    }
    let style = text::name(ui, TITLE);
    let most = (room / text::line(ui, style)).floor().max(1.0) as u32;
    let lines = text::lines(ui, title, style, width, most.min(TITLE_LINES))?;
    Ok((style, lines))
}

/// Draws the words at the top of `area` and returns the room below them.
pub(super) fn draw(
    ui: &mut Ui<'_>,
    area: Rect,
    cx: &Context<'_>,
    session: &Session,
) -> Result<Rect> {
    let buttons = live::buttons(ui, area, cx)?;
    let words = match buttons {
        Some(width) => area.split_right(width, TITLE_GAP).0,
        None => area,
    };
    let title = title_of(session, cx);
    let artist = session.track().artist.as_str();
    let artist_style = text::name(ui, BODY);
    let note = Text::LiveProtected.get(cx.lang);
    let note_style = text::frame(ui, CAPTION);
    let artist_row = match artist {
        "" => Row::NONE,
        _ => Row::new(text::line(ui, artist_style), 0.0, 1),
    };
    let shows = matches!(cx.models.around.live, Live::Shown { .. });
    let note_row = if shows {
        Row::new(text::line(ui, note_style), 0.0, 2)
    } else {
        Row::NONE
    };
    // What went wrong has to fit under the words.
    let kept = match cx.models.around.trouble {
        Some(_) => text::line(ui, note_style).max(NOTE_MARK) + WAVE_GAP,
        None => 0.0,
    };
    let room = area.height() - kept - artist_row.height - note_row.height;
    let (style, lines) = title_style(ui, title, words.width(), room)?;
    let title_row = Row::new(lines as f32 * text::line(ui, style), 0.0, 0);
    let within = Rect::new(
        words.left(),
        words.top(),
        words.width(),
        area.height() - kept,
    );
    let [first, second, third] = stack(within, [title_row, artist_row, note_row]);
    let mut bottom = area.top();
    if let Some(rect) = first {
        ui.label(
            rect,
            Label::new(title).style(style).lines(lines).id(TITLE_ID),
        )?;
        bottom = rect.bottom();
    }
    let second_line = |style| Label::new(artist).style(style).tone(Tone::Secondary);
    if let Some(rect) = second {
        ui.label(rect, second_line(artist_style).id(ARTIST))?;
        bottom = rect.bottom();
    }
    if let Some(rect) = third {
        let label = Label::new(note).style(note_style).tone(Tone::Tertiary);
        ui.label(rect, label.id(PROTECTED))?;
        bottom = rect.bottom();
    }
    // The buttons beside a single line of words reach below it.
    if buttons.is_some() {
        bottom = bottom.max(area.top() + live::BUTTONS_HEIGHT);
    }
    let left = (area.bottom() - bottom).max(0.0);
    Ok(Rect::new(area.left(), bottom, area.width(), left))
}

/// The sentence about what went wrong, in the place of the waveform. When
/// large text leaves it no place it is still there for a screen reader.
pub(super) fn trouble(ui: &mut Ui<'_>, room: Rect, sentence: &str) -> Result<()> {
    let style = text::frame(ui, CAPTION);
    let height = text::line(ui, style).max(NOTE_MARK);
    let size = Size::new(room.width(), height.min(room.height()));
    let row = ui.snap_rect(room.centered(size));
    if row.height() < WAVE_MIN {
        ui.record(TROUBLE, Role::Status, row).name(sentence);
        return Ok(());
    }
    let (mark, words) = row.split_left(NOTE_MARK, NOTE_GAP);
    let mark = mark.centered(Size::new(NOTE_MARK, NOTE_MARK));
    ui.icon(mark, Icon::Warning, Style::Outline, Tone::Warning)?;
    let label = Label::new(sentence).style(style).tone(Tone::Secondary);
    ui.label(words, label.id(TROUBLE))?;
    Ok(())
}
