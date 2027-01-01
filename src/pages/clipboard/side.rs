//! The chosen item beside the list: what it holds, where it came from,
//! and the buttons that work on it.

use super::model::ClipModel;
use super::offer::{self, Offer};
use super::{ADDED, CLIPBOARD, DELETE, OFFER, PIN, SOURCE, list, words};
use crate::clipboard::item::{Content, Item};
use crate::geometry::Rect;
use crate::goto;
use crate::icons::Icon;
use crate::media::source;
use crate::pages::badge;
use crate::pages::context::Context;
use crate::pages::{format, text};
use crate::platform::thumbnails::Found;
use crate::render::Result;
use crate::strings::Text;
use crate::theme::TextStyle;
use crate::theme::clipboard_page::{
    CONTROL_GAP, PICTURE_RADIUS, PREVIEW_CHARS, PREVIEW_LINES, PROBLEM_LINES, SIDE_GAP,
    SWATCH_HEIGHT, SWATCH_RADIUS,
};
use crate::theme::kit::{CONTROL, ICON_BUTTON, SPACE_TIGHT};
use crate::theme::typography::{BODY, CAPTION, HEADLINE};
use crate::ui::{Button, Image, Label, Picture, Role, Tone, Ui};

const PREVIEW: crate::ui::Id = CLIPBOARD.child("preview");
const ORIGIN: crate::ui::Id = CLIPBOARD.child("origin");
const RESULT: crate::ui::Id = CLIPBOARD.child("result");

pub(super) fn draw(
    ui: &mut Ui<'_>,
    zone: Rect,
    item: &Item,
    added: bool,
    clip: &ClipModel<'_>,
    cx: &Context<'_>,
) -> Result<()> {
    let (above, buttons) = zone.split_bottom(CONTROL, SIDE_GAP);
    let offer = offer::of(item, cx);
    let above = draw_origin(ui, above, item, added, clip, cx)?;
    draw_preview(ui, above, item, offer.as_ref(), clip, cx)?;
    draw_buttons(ui, buttons, item, offer.as_ref(), added, cx)
}

/// The small line above the buttons: where the item came from, or what
/// there is to say about the last thing the user did. Returns the room
/// above it.
fn draw_origin(
    ui: &mut Ui<'_>,
    area: Rect,
    item: &Item,
    added: bool,
    clip: &ClipModel<'_>,
    cx: &Context<'_>,
) -> Result<Rect> {
    let style = text::frame(ui, CAPTION);
    let line = text::line(ui, style);
    let (words, tone, id, most) = match clip.problem {
        Some(problem) => (problem.to_owned(), Tone::Warning, ORIGIN, PROBLEM_LINES),
        None if added => (
            Text::ClipAdded.get(cx.lang).to_owned(),
            Tone::Positive,
            ADDED,
            PROBLEM_LINES,
        ),
        None => (words::origin(item, cx), Tone::Tertiary, ORIGIN, 1),
    };
    let lines = text::lines(ui, &words, style, area.width(), most)?;
    let (above, rect) = area.split_bottom(lines as f32 * line, SPACE_TIGHT);
    let source = item
        .source_app()
        .filter(|app| tone == Tone::Tertiary && goto::reachable(app, cx.models.windows));
    let tone = match source {
        Some(app) => source_button(ui, rect, &words, app, style, cx)?,
        None => tone,
    };
    let label = Label::new(&words).style(style).tone(tone);
    ui.label(rect, label.lines(lines).id(id))?;
    Ok(above)
}

/// Makes the line that names the app a way to it: as wide as its words.
/// Returns the tone of those words, which brighten under the pointer.
fn source_button(
    ui: &mut Ui<'_>,
    rect: Rect,
    words: &str,
    app: &str,
    style: TextStyle,
    cx: &Context<'_>,
) -> Result<Tone> {
    let width = text::width(ui, words, style)?.ceil().min(rect.width());
    let hit = ui.snap_rect(Rect::new(rect.left(), rect.top(), width, rect.height()));
    let name = badge::label(cx.lang, &source::name(app));
    ui.record(SOURCE, Role::Button, hit)
        .name(&name)
        .detail(&name);
    let levels = ui.levels(SOURCE, false);
    ui.focus_ring(hit, SPACE_TIGHT, levels.focus, false);
    Ok(if levels.hover.max(levels.focus) > 0.0 {
        Tone::Primary
    } else {
        Tone::Tertiary
    })
}

/// What the item holds, as large as the room allows.
fn draw_preview(
    ui: &mut Ui<'_>,
    area: Rect,
    item: &Item,
    offer: Option<&Offer>,
    clip: &ClipModel<'_>,
    cx: &Context<'_>,
) -> Result<()> {
    match item.content() {
        Content::Image(image) => {
            let longest = (area.width() * cx.env.scale).ceil() as u32;
            let found = clip.pictures.find(image, longest);
            let picture = match &found {
                Found::Ready(pixels) => Picture::Ready(pixels),
                Found::Waiting => Picture::Loading,
                Found::Failed => Picture::Missing,
            };
            let name = words::title(item, cx.lang, PREVIEW_CHARS);
            let image = Image::new(&name, picture)
                .contain()
                .radius(PICTURE_RADIUS)
                .fallback(Icon::Image);
            ui.image(PREVIEW, area, image)
        }
        Content::Files(paths) => {
            let names = item.label().replace(", ", "\n");
            let count = format::file_count(cx.lang, paths.len());
            let (top, rest) = split_line(ui, area);
            let label = Label::new(&count).style(text::frame(ui, CAPTION));
            ui.label(top, label.tone(Tone::Secondary).id(RESULT))?;
            paragraph(ui, rest, &names)
        }
        Content::Text(content) => {
            let held = words::start_of(&content.plain, PREVIEW_CHARS);
            if let Some(shade) = list::shade_of(item) {
                return swatch(ui, area, shade, &held);
            }
            match offer.and_then(|offer| offer.result.as_deref()) {
                Some(result) => answer(ui, area, &held, result),
                None => paragraph(ui, area, &held),
            }
        }
    }
}

fn split_line(ui: &Ui<'_>, area: Rect) -> (Rect, Rect) {
    let line = text::line(ui, text::frame(ui, CAPTION));
    area.split_top(line, SPACE_TIGHT)
}

/// As many lines of `words` as fit.
fn paragraph(ui: &mut Ui<'_>, area: Rect, words: &str) -> Result<()> {
    let line = text::line(ui, BODY);
    let room = (area.height() / line).floor().max(1.0) as u32;
    let lines = text::lines(ui, words, BODY, area.width(), room.min(PREVIEW_LINES))?;
    let rect = Rect::new(area.left(), area.top(), area.width(), lines as f32 * line);
    ui.label(rect, Label::new(words).lines(lines).id(PREVIEW))?;
    Ok(())
}

/// The colour itself, and how it was written under it.
fn swatch(ui: &mut Ui<'_>, area: Rect, shade: crate::theme::Color, held: &str) -> Result<()> {
    let line = text::line(ui, BODY);
    let height = SWATCH_HEIGHT.min(area.height() - line - SPACE_TIGHT);
    let (card, rest) = area.split_top(height.max(0.0), SPACE_TIGHT);
    let rect = ui.snap_rect(card);
    let edge = ui.hairline();
    let painter = ui.painter();
    painter.fill_rounded(rect.grown(edge), SWATCH_RADIUS, ui.palette().rim);
    painter.fill_rounded(rect, SWATCH_RADIUS, shade);
    ui.record(PREVIEW.child("swatch"), Role::Image, rect)
        .name(held);
    let (words, _) = rest.split_top(line, 0.0);
    ui.label(words, Label::new(held).id(PREVIEW))?;
    Ok(())
}

/// A sum with its answer, or a colour in another notation: what was
/// copied, small, and what a click would give, large.
fn answer(ui: &mut Ui<'_>, area: Rect, held: &str, result: &str) -> Result<()> {
    let large = text::name(ui, HEADLINE).tabular();
    let big = text::line(ui, large);
    let (question, rest) = split_line(ui, area);
    let small = Label::new(held).style(text::frame(ui, CAPTION));
    ui.label(question, small.tone(Tone::Secondary).id(PREVIEW))?;
    let (value, _) = rest.split_top(big.min(rest.height()), 0.0);
    ui.label(value, Label::new(result).style(large).id(RESULT))?;
    Ok(())
}

fn draw_buttons(
    ui: &mut Ui<'_>,
    area: Rect,
    item: &Item,
    offer: Option<&Offer>,
    added: bool,
    cx: &Context<'_>,
) -> Result<()> {
    let lang = cx.lang;
    let (rest, delete) = area.split_right(ICON_BUTTON, CONTROL_GAP);
    let (rest, pin) = rest.split_right(ICON_BUTTON, CONTROL_GAP);
    if let Some(offer) = offer {
        let label = offer.label.get(lang);
        let width = ui.button_width(label)?.min(rest.width());
        let rect = Rect::new(rest.left(), rest.top(), width, CONTROL);
        let button = Button::new(label).disabled(added && offer::adds(offer));
        ui.button(OFFER, rect, button)?;
    }
    let name = if item.is_pinned() {
        Text::ClipUnpin
    } else {
        Text::ClipPin
    };
    let button = Button::new(name.get(lang));
    let button = button.second_form(item.is_pinned());
    ui.icon_button(PIN, pin, button, Icon::Pin)?;
    let button = Button::new(Text::ClipDelete.get(lang));
    let button = button.detail(Text::ClipDeleteHint.get(lang));
    ui.icon_button(DELETE, delete, button, Icon::Close)
}
