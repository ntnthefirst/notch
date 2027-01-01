//! One card: its surface, its title line, and what is wrong with it.

use super::body;
use super::{Target, WIDGETS};
use crate::geometry::{Rect, Size};
use crate::icons::{Icon, Style};
use crate::pages::context::Context;
use crate::pages::format::remaining_minutes;
use crate::pages::text;
use crate::render::Result;
use crate::strings::{Lang, Text};
use crate::theme::kit::SPACE_TIGHT;
use crate::theme::typography::{BODY, CAPTION};
use crate::theme::widgets::{
    CARD_CORNER, CARD_PADDING, CARD_PADDING_BLOCK, ELEMENT_GAP, TITLE_ICON, TITLE_ICON_GAP,
    TROUBLE_LINES,
};
use crate::ui::{Id, Label, Role, Status, Tone, Ui};
use crate::widgets::board::{Broken, Card};
use crate::widgets::layout::{Layout, Room, View, layout_in};

/// The icon of a widget: one of its own for those that come with the app,
/// and the one of the page for every other.
pub(super) fn icon_of(id: &str) -> Icon {
    match id {
        "weather" => Icon::Globe,
        "countdown" => Icon::Timer,
        "checklist" => Icon::Check,
        "github-stars" => Icon::Star,
        "system-health" => Icon::Display,
        _ => Icon::Widgets,
    }
}

fn surface(ui: &Ui<'_>, rect: Rect) {
    let palette = ui.palette();
    let painter = ui.painter();
    painter.fill_rounded(rect, CARD_CORNER, palette.surface);
    let line = ui.hairline();
    painter.stroke_rounded(rect.grown(-line / 2.0), CARD_CORNER, line, palette.rim);
}

/// The room between the sides of a card, on its title line.
fn title_line(ui: &Ui<'_>, rect: Rect) -> Rect {
    let height = text::line(ui, text::frame(ui, CAPTION));
    Rect::new(
        rect.left() + CARD_PADDING,
        rect.top() + CARD_PADDING_BLOCK,
        rect.width() - 2.0 * CARD_PADDING,
        height,
    )
}

/// The icon and the title, with `beside` at the far end of their line.
fn header(
    ui: &mut Ui<'_>,
    id: Id,
    line: Rect,
    icon: Icon,
    title: &str,
    beside: Option<(&str, Tone)>,
) -> Result<()> {
    let (mark, rest) = line.split_left(TITLE_ICON, TITLE_ICON_GAP);
    let square = mark.centered(Size::new(TITLE_ICON, TITLE_ICON));
    ui.icon(square, icon, Style::Outline, Tone::Tertiary)?;
    let style = text::frame(ui, CAPTION);
    let mut words = rest;
    if let Some((shown, tone)) = beside {
        let width = text::width(ui, shown, style)?.min(rest.width() / 2.0);
        let (left, right) = rest.split_right(width, SPACE_TIGHT);
        words = left;
        let label = Label::new(shown).style(style).tone(tone).trailing();
        ui.label(right, label.id(id.child("beside")))?;
    }
    let label = Label::new(title).style(style).tone(Tone::Secondary);
    ui.label(words, label.id(id.child("title")))?;
    Ok(())
}

/// How long ago the content of a card was as it should be.
fn age(lang: Lang, ms: u64) -> String {
    let ago = remaining_minutes(lang, ms.max(1));
    format!("{ago} {}", Text::WidgetsAgeOld.get(lang))
}

/// The height the sentence about a problem takes at the foot of a card.
fn footer_height(ui: &Ui<'_>, rect: Rect, sentence: &str) -> Result<f32> {
    let style = text::frame(ui, CAPTION);
    let width = rect.width() - 2.0 * CARD_PADDING - TITLE_ICON - TITLE_ICON_GAP;
    let lines = text::lines(ui, sentence, style, width, TROUBLE_LINES)?;
    Ok(lines as f32 * text::line(ui, style))
}

fn footer(ui: &mut Ui<'_>, id: Id, rect: Rect, height: f32, sentence: &str) -> Result<()> {
    let foot = Rect::new(
        rect.left() + CARD_PADDING,
        rect.bottom() - CARD_PADDING_BLOCK - height,
        rect.width() - 2.0 * CARD_PADDING,
        height,
    );
    let style = text::frame(ui, CAPTION);
    let (mark, words) = foot.split_left(TITLE_ICON, TITLE_ICON_GAP);
    let first = Rect::new(mark.left(), mark.top(), TITLE_ICON, text::line(ui, style));
    let square = first.centered(Size::new(TITLE_ICON, TITLE_ICON));
    ui.icon(square, Icon::Warning, Style::Outline, Tone::Warning)?;
    let label = Label::new(sentence).style(style).tone(Tone::Secondary);
    let lines = label.lines(TROUBLE_LINES);
    ui.label(words, lines.id(id.child("trouble")))?;
    Ok(())
}

/// The part of a card below its title.
fn under_title(ui: &Ui<'_>, rect: Rect) -> Rect {
    let top = title_line(ui, rect).bottom() + ELEMENT_GAP;
    Rect::new(
        rect.left() + CARD_PADDING,
        top,
        rect.width() - 2.0 * CARD_PADDING,
        rect.bottom() - CARD_PADDING_BLOCK - top,
    )
}

fn view<'a>(card: &'a Card, lang: Lang, fahrenheit: bool) -> View<'a> {
    View {
        data: card.data.as_ref(),
        ticks: &card.ticks,
        lang,
        fahrenheit,
    }
}

/// How the card is laid out in `rect` at the text size of the frame, and
/// the height its foot takes.
fn arrange(
    ui: &Ui<'_>,
    rect: Rect,
    card: &Card,
    (lang, fahrenheit): (Lang, bool),
) -> Result<(Layout, f32)> {
    let foot = match &card.trouble {
        Some(sentence) => footer_height(ui, rect, sentence)?,
        None => 0.0,
    };
    let room = Room {
        frame: text::line(ui, text::frame(ui, BODY)) / BODY.line,
        name: text::line(ui, text::name(ui, BODY)) / BODY.line,
        reserved: if foot > 0.0 { foot + SPACE_TIGHT } else { 0.0 },
    };
    Ok((
        layout_in(&card.widget, &view(card, lang, fahrenheit), room),
        foot,
    ))
}

pub(super) fn draw(
    ui: &mut Ui<'_>,
    rect: Rect,
    card: &Card,
    cx: &Context<'_>,
    targets: &mut Vec<Target>,
) -> Result<()> {
    let id = WIDGETS.child("card").child(card.widget.id.as_str());
    let (layout, foot) = arrange(ui, rect, card, (cx.lang, cx.regional.fahrenheit))?;
    let title = card
        .widget
        .title
        .render_in(card.data.as_ref(), cx.lang, cx.regional.fahrenheit)
        .text;
    surface(ui, rect);
    // A reader hears what "+2" stands for with the name of the card.
    let name = match layout.hidden {
        0 => title.clone(),
        count => format!("{title}, {count} {}", Text::WidgetsMore.get(cx.lang)),
    };
    ui.group(id, Role::Group, rect, &name, |ui| {
        let ago = card.good_ms.filter(|_| card.trouble.is_some());
        let ago = ago.map(|good| age(cx.lang, cx.now_ms().saturating_sub(good)));
        let more = (layout.hidden > 0).then(|| format!("+{}", layout.hidden));
        // Nothing but a sentence or a ring while there is nothing yet.
        let network = card.widget.source.as_ref().is_some_and(|s| s.is_network());
        let empty = network && card.data.is_none();
        let beside = match (&ago, &more) {
            (Some(ago), _) => Some((ago.as_str(), Tone::Warning)),
            (None, Some(more)) if !empty => Some((more.as_str(), Tone::Tertiary)),
            _ => None,
        };
        let line = title_line(ui, rect);
        let icon = icon_of(card.widget.id.as_str());
        header(ui, id, line, icon, &title, beside)?;
        if empty {
            let below = under_title(ui, rect);
            let status = match &card.trouble {
                Some(sentence) => Status::failed(sentence, "").icon(Icon::Warning, Tone::Warning),
                None => Status::loading(Text::WidgetsFetching.get(cx.lang)),
            };
            return ui.status(id.child("state"), below, status);
        }
        body::draw(ui, id, rect.origin, card, &layout, targets)?;
        match &card.trouble {
            Some(sentence) => footer(ui, id, rect, foot, sentence),
            None => Ok(()),
        }
    })
}

/// A file that is not a widget: its name, and what is wrong with it.
pub(super) fn draw_broken(
    ui: &mut Ui<'_>,
    rect: Rect,
    broken: &Broken,
    cx_lang: Lang,
) -> Result<()> {
    let id = WIDGETS.child("broken").child(&broken.file);
    surface(ui, rect);
    ui.group(id, Role::Group, rect, &broken.file, |ui| {
        let line = title_line(ui, rect);
        header(ui, id, line, Icon::Warning, &broken.file, None)?;
        let below = under_title(ui, rect);
        let style = text::frame(ui, CAPTION);
        let (head, below) = below.split_top(text::line(ui, style), SPACE_TIGHT);
        let what = Text::WidgetsNotAWidget.get(cx_lang);
        ui.label(head, Label::new(what).style(style).id(id.child("what")))?;
        let fit = (below.height() / text::line(ui, style)).floor().max(1.0) as u32;
        let label = Label::new(&broken.sentence)
            .style(style)
            .tone(Tone::Secondary)
            .lines(fit)
            .id(id.child("why"));
        ui.label(below, label)?;
        Ok(())
    })
}
