//! The rail on the left of the calendar page: which month it is, and the
//! buttons that move through time. It stays where it is while the strip
//! unfolds.

use super::CALENDAR;
use super::turn::{Shown, Turn};
use super::unfold::Unfold;
use crate::calendar::date::Date;
use crate::geometry::{Point, Rect};
use crate::icons::Icon;
use crate::pages::{Context, format, text};
use crate::render::text::Fit;
use crate::render::{Fade, Result};
use crate::strings::{Lang, Text};
use crate::theme::calendar_page::{RAIL_BUTTON_GAP, TURN_FADE};
use crate::theme::kit::ICON_BUTTON;
use crate::theme::typography::{CAPTION, DISPLAY, HEADLINE, TITLE, Weight};
use crate::theme::{Color, TextStyle};
use crate::ui::{Button, Id, Role, Ui, icon_inset};

const MONTH: Id = CALENDAR.child("month");
/// Unfolds the strip into the month, and folds it up again.
pub const TOGGLE: Id = CALENDAR.child("unfold");
/// Back to today.
pub(super) const TODAY: Id = CALENDAR.child("today");
/// The month before and the one after.
pub(super) const EARLIER: Id = CALENDAR.child("earlier");
pub const LATER: Id = CALENDAR.child("later");

const MONTHS_PER_YEAR: i32 = 12;

pub(super) struct Rail<'r> {
    pub(super) turn: &'r Turn,
    pub(super) unfold: Unfold,
    /// Whether the month is open, or opening.
    pub(super) is_open: bool,
    /// Whether today is the day that is looked at.
    pub(super) on_today: bool,
    /// The month of the day that is looked at.
    pub(super) month: Date,
}

impl Rail<'_> {
    pub(super) fn draw(&self, ui: &mut Ui<'_>, rail: Rect, cx: &Context<'_>) -> Result<()> {
        self.draw_month(ui, rail, cx)?;
        let (upper, lower) = buttons(rail);
        let there = self.unfold.weeks();
        if there > 0.0 {
            let painter = ui.painter();
            painter.translucent(rail, there, || {
                let earlier = Button::new(Text::CalendarEarlier.get(cx.lang)).faint();
                ui.icon_button(EARLIER, upper[0], earlier, Icon::ChevronLeft)?;
                let later = Button::new(Text::CalendarLater.get(cx.lang)).faint();
                ui.icon_button(LATER, upper[1], later, Icon::ChevronRight)
            })?;
        }
        let (label, icon) = if self.is_open {
            (Text::CalendarFold, Icon::ChevronUp)
        } else {
            (Text::CalendarUnfold, Icon::ChevronDown)
        };
        // Its icon begins the row, under the month.
        let toggle = lower[0].moved(-icon_inset(lower[0].width()), 0.0);
        ui.icon_button(TOGGLE, toggle, Button::new(label.get(cx.lang)), icon)?;
        if !self.on_today {
            let today = Button::new(Text::CalendarToToday.get(cx.lang));
            ui.icon_button(TODAY, lower[1], today, Icon::Calendar)?;
        }
        Ok(())
    }

    /// The month, large, and the year under it. The next month pushes the
    /// one before it out, and the year only moves when it changes.
    fn draw_month(&self, ui: &mut Ui<'_>, rail: Rect, cx: &Context<'_>) -> Result<()> {
        let month = month_style(ui, cx.lang, rail.width())?;
        let year = text::frame(ui, CAPTION.tabular());
        let (upper, lower) = (text::line(ui, month), text::line(ui, year));
        let place = Rect::new(rail.left(), rail.top(), rail.width(), upper + lower);
        let name = format!(
            "{} {}",
            format::month_long(cx.lang, self.month),
            self.month.year()
        );
        ui.record(MONTH, Role::Header, place).name(&name);
        let (top, bottom) = place.split_top(upper, 0.0);
        let shown = self.turn.showing(cx.env.now);
        let years = shown.map(|shown| shown.map(|shown| shown.month.year()));
        let same_year = years[1].is_none_or(|year| Some(year) == years[0]);
        let ink = ui.palette().text;
        self.slide(ui, top, |ui, shown, rect| {
            let word = format::month_short(cx.lang, shown.month);
            write(ui, rect, word, month, ink)
        })?;
        let faint = ui.palette().text_tertiary;
        let written = |ui: &Ui<'_>, month: Date, rect: Rect| {
            write(ui, rect, &month.year().to_string(), year, faint)
        };
        if same_year {
            return written(ui, self.month, bottom);
        }
        self.slide(ui, bottom, |ui, shown, rect| written(ui, shown.month, rect))
    }

    /// Draws what comes and what leaves in `rect`, one above the other.
    fn slide(
        &self,
        ui: &mut Ui<'_>,
        rect: Rect,
        draw: impl Fn(&Ui<'_>, Shown, Rect) -> Result<()>,
    ) -> Result<()> {
        let shown = self.turn.showing(ui.env().now);
        let fade = if shown[1].is_some() { TURN_FADE } else { 0.0 };
        ui.clipped(rect, Fade::Vertical(fade, fade), |ui| {
            for shown in shown.into_iter().flatten() {
                draw(ui, shown, rect.moved(0.0, shown.off * rect.height()))?;
            }
            Ok(())
        })
    }
}

/// The two rows of two buttons at the foot of the rail.
fn buttons(rail: Rect) -> ([Rect; 2], [Rect; 2]) {
    let button = |column: f32, row: f32| {
        let step = ICON_BUTTON + RAIL_BUTTON_GAP;
        Rect::new(
            rail.left() + column * step,
            rail.bottom() - ICON_BUTTON - row * step,
            ICON_BUTTON,
            ICON_BUTTON,
        )
    };
    (
        [button(0.0, 1.0), button(1.0, 1.0)],
        [button(0.0, 0.0), button(1.0, 0.0)],
    )
}

/// The largest style in which the widest of the months fits, so all
/// twelve are the same size.
fn month_style(ui: &Ui<'_>, lang: Lang, width: f32) -> Result<TextStyle> {
    let styles =
        [DISPLAY, HEADLINE, TITLE].map(|style| text::frame(ui, style.weight(Weight::Bold)));
    let mut widest = (0.0, "");
    for index in 0..MONTHS_PER_YEAR {
        let word = format::month_short(lang, Date::MIN.add_months(index));
        let width = text::width(ui, word, styles[0])?;
        if width > widest.0 {
            widest = (width, word);
        }
    }
    text::fitting(ui, widest.1, styles, width)
}

fn write(ui: &Ui<'_>, rect: Rect, words: &str, style: TextStyle, ink: Color) -> Result<()> {
    let layout = ui.typesetter().layout(words, style, Fit::FREE)?;
    let origin = Point::new(ui.snap(rect.left()), ui.snap(rect.top()));
    ui.painter().text(&layout, origin, ink);
    Ok(())
}
