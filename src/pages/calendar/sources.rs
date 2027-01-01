//! Which calendars are shown and how fetching them stands, under the line
//! to type in. The links themselves are secrets and stay with the app:
//! here is only the way to the settings, where they are added.

use super::CALENDAR;
use super::model::{Listed, Planner, Standing, Syncing};
use crate::geometry::{Point, Rect, Size};
use crate::icons::{Icon, Style};
use crate::pages::regional::Regional;
use crate::pages::{Context, format, text};
use crate::render::Result;
use crate::strings::{Lang, Text};
use crate::theme::calendar;
use crate::theme::calendar_page::SWATCHES;
use crate::theme::days::{DOT, DOT_GAP};
use crate::theme::kit::{FIELD_PAD, ICON, ICON_BUTTON, RADIUS_SMALL, SPACE, SPACE_TIGHT};
use crate::theme::typography::CAPTION;
use crate::ui::{Button, Id, Label, Role, Tone, Ui};

/// Leads to the settings of the calendars.
pub(super) const SOURCES: Id = CALENDAR.child("sources");
/// Fetches them now.
pub(super) const REFRESH: Id = CALENDAR.child("refresh");

/// The most lines a sentence about what went wrong takes.
const LINES: u32 = 3;

/// How the calendars stand together: the worst of them counts.
fn standing(calendars: &[Listed]) -> Standing {
    let mut all = Standing::Fresh;
    for listed in calendars {
        match listed.standing {
            Standing::Failed(failure) => return Standing::Failed(failure),
            Standing::Loading => all = Standing::Loading,
            Standing::Fresh => {}
        }
    }
    all
}

pub(super) fn draw(
    ui: &mut Ui<'_>,
    rect: Rect,
    cx: &Context<'_>,
    planner: &Planner<'_>,
) -> Result<()> {
    let lang = cx.lang;
    let calendars = planner.calendars;
    if rect.height() < ICON_BUTTON.max(text::line(ui, CAPTION)) {
        // Large text left no room for it.
        return Ok(());
    }
    if calendars.is_empty() {
        let mark =
            |ui: &mut Ui<'_>, place| ui.icon(place, Icon::Link, Style::Outline, Tone::Tertiary);
        return line(ui, rect, Text::CalendarAdd.get(lang), 1, ICON, mark);
    }
    let (about, refresh) = rect.split_right(ICON_BUTTON, SPACE_TIGHT);
    let standing = standing(calendars);
    match standing {
        Standing::Failed(failure) => {
            let mark = |ui: &mut Ui<'_>, place| {
                ui.icon(place, Icon::Warning, Style::Outline, Tone::Warning)
            };
            line(ui, about, failure.sentence(lang), LINES, ICON, mark)
        }
        Standing::Loading => {
            let sentence = Text::CalendarLoading.get(lang);
            let mark = |ui: &mut Ui<'_>, place| {
                ui.progress_ring(SOURCES.child("busy"), place, sentence, None)
            };
            line(ui, about, sentence, 1, ICON, mark)
        }
        Standing::Fresh => draw_names(ui, about, calendars),
    }?;
    let button = Rect::new(
        refresh.left(),
        refresh.bottom() - ICON_BUTTON,
        ICON_BUTTON,
        ICON_BUTTON,
    );
    let tip = tooltip(lang, cx.regional, planner.sync, standing);
    let again = Button::new(Text::CalendarRefresh.get(lang))
        .faint()
        .detail(&tip)
        .turning(planner.sync.busy);
    ui.icon_button(REFRESH, button, again, Icon::Refresh)
}

/// What the button that fetches says under the pointer: what is wrong, or
/// when something last came in.
fn tooltip(lang: Lang, regional: Regional, sync: Syncing, standing: Standing) -> String {
    let updated = |text: Text, at| text.get(lang).replace("{}", &format::clock(regional, at));
    match (standing, sync.updated) {
        _ if sync.busy => Text::SyncBusy.get(lang).to_owned(),
        (Standing::Failed(failure), _) => failure.sentence(lang).to_owned(),
        (_, Some(at)) => updated(Text::SyncedAt, at),
        (_, None) => String::new(),
    }
}

/// Every calendar by name, with the colours of the first few in front.
fn draw_names(ui: &mut Ui<'_>, rect: Rect, calendars: &[Listed]) -> Result<()> {
    let names: Vec<&str> = calendars
        .iter()
        .map(|listed| listed.name.as_str())
        .collect();
    let names = names.join(", ");
    let shown = calendars.len().min(SWATCHES);
    let width = shown as f32 * (DOT + DOT_GAP) - DOT_GAP;
    let mark = |ui: &mut Ui<'_>, place: Rect| {
        for (index, listed) in calendars.iter().take(SWATCHES).enumerate() {
            let left = place.left() + index as f32 * (DOT + DOT_GAP);
            let dot = Point::new(ui.snap(left) + DOT / 2.0, ui.snap(place.center().y));
            let color = calendar::colour_on(ui.palette(), listed.colour);
            ui.painter().fill_circle(dot, DOT / 2.0, color);
        }
        Ok(())
    };
    line(ui, rect, &names, 1, width, mark)
}

/// A line of small print at the foot of `rect` with a mark in front. All
/// of it leads to the settings.
fn line(
    ui: &mut Ui<'_>,
    rect: Rect,
    words: &str,
    most: u32,
    mark_width: f32,
    draw_mark: impl FnOnce(&mut Ui<'_>, Rect) -> Result<()>,
) -> Result<()> {
    let small = text::line(ui, CAPTION);
    let room = (rect.width() - mark_width - 2.0 * FIELD_PAD - SPACE).max(0.0);
    let fits = (rect.height() / small).floor().max(1.0) as u32;
    let lines = text::lines(ui, words, CAPTION, room, most.min(fits))?;
    let height = (lines as f32 * small).max(ICON_BUTTON).min(rect.height());
    let place = Rect::new(rect.left(), rect.bottom() - height, rect.width(), height);
    let place = ui.snap_rect(place);
    ui.record(SOURCES, Role::ListItem, place).name(words);
    let levels = ui.levels(SOURCES, false);
    let palette = ui.palette();
    if levels.active() > 0.0 {
        let fill = palette.fill_hover.faded(levels.active());
        ui.painter().fill_rounded(place, RADIUS_SMALL, fill);
    }
    ui.focus_ring(place, RADIUS_SMALL, levels.focus, true);
    let inner = Rect::new(
        place.left() + FIELD_PAD,
        place.top(),
        (place.width() - 2.0 * FIELD_PAD).max(0.0),
        place.height(),
    );
    let (mark, about) = inner.split_left(mark_width, SPACE);
    let middle = mark.centered(Size::new(mark_width, ICON));
    draw_mark(ui, middle)?;
    let about = about.centered(Size::new(about.width(), lines as f32 * small));
    let label = Label::new(words)
        .style(CAPTION)
        .tone(Tone::Secondary)
        .lines(lines)
        .id(SOURCES.child("words"));
    ui.label(about, label)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::date::Time;
    use crate::calendar::sync::Failure;

    #[test]
    fn the_button_says_when_or_what_is_wrong() {
        let done = Syncing {
            busy: false,
            updated: Time::new(14, 2, 0),
        };
        let told = |sync, standing| tooltip(Lang::Nl, Regional::USUAL, sync, standing);
        assert_eq!(told(done, Standing::Fresh), "Bijgewerkt om 14:02");
        let busy = Syncing { busy: true, ..done };
        assert_eq!(told(busy, Standing::Fresh), "Bezig met bijwerken");
        let offline = Standing::Failed(Failure::Offline);
        assert_eq!(told(done, offline), Failure::Offline.sentence(Lang::Nl));
        assert_eq!(told(Syncing::default(), Standing::Fresh), "");
    }
}
