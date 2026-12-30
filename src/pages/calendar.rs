//! The calendar page. A strip of days that never ends and unfolds into
//! the month, the agenda of the day in its middle, and a line in which a
//! new event is typed the way someone would say it.

mod agenda;
mod bar;
mod detail;
mod effect;
mod entry;
mod grid;
mod input;
mod model;
mod notice;
mod rail;
mod reel;
mod sheet;
mod sources;
mod turn;
mod unfold;
mod words;

#[cfg(test)]
#[cfg(feature = "dev")]
mod tests;

/// The elements a scene or a test of the app clicks on.
#[cfg(feature = "dev")]
pub mod handles {
    pub use super::agenda::event_id;
    pub use super::entry::FIELD;
    pub use super::rail::TOGGLE as UNFOLD;
    pub use super::sheet::DAYS;
    #[cfg(test)]
    pub use super::{detail::DELETE, notice::UNDO, rail::LATER};
}

pub use effect::{CalendarEffect, Uid};
pub use model::{Listed, Notice, Planner, Standing};

use super::context::Context;
use super::days::{self, Styles};
use super::effect::Reply;
use super::input::Loose;
use super::layout::hairline_between;
use super::page::{Drag, Page, PageId, Want, Wants};
use super::shared::Place;
use super::text;
use crate::calendar::date::Date;
use crate::geometry::Rect;
use crate::motion::Animated;
use crate::render::Result;
use crate::theme::calendar_page::{ENTRY_GAP, NOTICE_GAP, UNFOLD};
use crate::theme::motion::{QUICK, SETTLE_FRACTION};
use crate::theme::typography::CAPTION;
use crate::ui::{Action, Id, Ui};
use agenda::List;
use detail::Detail;
use entry::Typed;
use grid::{Field, Lines};
use input::Notches;
use rail::Rail;
use reel::Reel;
use sheet::{Mark, Sheet};
use turn::Turn;
use unfold::{Side, Unfold, Zones};

/// Every element of the page is named under this.
const CALENDAR: Id = Id::new("calendar");

/// The calendar page: which day is looked at, how far the month is
/// unfolded, which event is open, and what is being typed.
#[derive(Debug)]
pub struct Calendar {
    reel: Reel,
    turn: Turn,
    /// How far the strip is unfolded, from 0 to 1, and whether that is
    /// where it is going.
    unfold: Animated,
    is_open: bool,
    mark: Mark,
    list: List,
    detail: Option<Detail>,
    /// The agenda and one event take each other's place: how far the one
    /// that shows has come.
    swap: Animated,
    typed: Typed,
    notches: Notches,
    /// The day it was at the last frame.
    today: Date,
    /// Where the days were drawn, for what the pointer does on them.
    days: Rect,
}

impl Default for Calendar {
    fn default() -> Self {
        Self {
            reel: Reel::new(Date::MIN),
            turn: Turn::new(Date::MIN),
            unfold: Animated::new(0.0).with_precision(SETTLE_FRACTION),
            is_open: false,
            mark: Mark::new(),
            list: List::default(),
            detail: None,
            swap: Animated::new(1.0).with_precision(SETTLE_FRACTION),
            typed: Typed::default(),
            notches: Notches::default(),
            today: Date::MIN,
            days: Rect::new(0.0, 0.0, 0.0, 0.0),
        }
    }
}

impl Page for Calendar {
    fn id(&self) -> PageId {
        PageId::Calendar
    }

    fn draw(&mut self, ui: &mut Ui<'_>, place: &mut Place<'_>, cx: &Context<'_>) -> Result<()> {
        self.keep_up(ui, cx);
        let styles = Styles::new(ui);
        let lines = Lines {
            letter: text::line(ui, styles.letter),
            figure: text::line(ui, styles.today),
        };
        let unfold = Unfold::new(self.unfold.sample(cx.env.now).value);
        let zones = Zones::new(place.area(), lines.height(), unfold);
        let strip = Zones::new(place.area(), lines.height(), Unfold::new(0.0)).days;
        self.days = zones.days;
        let day = self.reel.day(cx.env.now);
        let rail = Rail {
            turn: &self.turn,
            unfold,
            is_open: self.is_open,
            on_today: day == self.today,
            month: day.first_of_month(),
        };
        rail.draw(ui, zones.rail, cx)?;
        let field = Field {
            zone: zones.days,
            center: strip.center().x,
            lines,
            unfold,
            middle: self.reel.middle(cx.env.now),
            day,
            month: day.first_of_month(),
        };
        self.mark.follow(&field, cx.env.now, cx.env.pace);
        if !self.mark.is_settled(cx.env.now) {
            ui.animate();
        }
        self.draw_days(ui, cx, field, styles)?;
        let left = Rect::new(
            zones.under.left(),
            zones.agenda.top(),
            zones.under.width(),
            zones.agenda.height(),
        );
        hairline_between(ui, left, zones.agenda);
        self.draw_under(ui, cx, zones, unfold)?;
        self.draw_agenda(ui, cx, zones.agenda, unfold)
    }

    fn act(&mut self, action: Action, cx: &Context<'_>, reply: &mut Reply<'_>) {
        self.acted(action, cx, reply);
    }

    fn loose(&mut self, input: Loose, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
        match input {
            Loose::Key(stroke) => self.key(stroke, cx, reply),
            Loose::Text(typing) => {
                let is_typing = reply.kit.interaction().focused() == Some(entry::FIELD);
                is_typing && typing.enter(&mut self.typed.editor)
            }
            Loose::Wheel(wheel) => self.wheel(wheel, cx, reply),
        }
    }

    fn drag(&mut self, drag: Drag, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
        self.dragged(drag, cx, reply)
    }

    fn shown(&mut self, cx: &Context<'_>) {
        // The page opens on today, whatever was looked at before.
        self.today = cx.wall.local.date();
        self.reel.put(self.today);
        self.turn = Turn::new(self.today);
        self.detail = None;
    }

    fn hidden(&mut self) {
        self.list = List::default();
        self.detail = None;
    }

    fn wants(&self, _cx: &Context<'_>) -> Wants {
        Wants::NONE.with(Want::Agenda)
    }
}

impl Calendar {
    /// Takes in what went by since the last frame: fingers that let go,
    /// midnight, a month that was left, an event that is gone.
    fn keep_up(&mut self, ui: &mut Ui<'_>, cx: &Context<'_>) {
        let (now, pace) = (cx.env.now, cx.env.pace);
        self.reel.settle(now, pace);
        let today = cx.wall.local.date();
        if today != self.today {
            // Whoever was looking at today goes on looking at today.
            if self.reel.day(now) == self.today {
                self.reel.put(today);
            }
            self.today = today;
        }
        self.turn.follow(self.reel.day(now), now, pace);
        if let (Some(detail), Some(planner)) = (&self.detail, cx.models.planner)
            && detail.which.find(planner.agenda).is_none()
        {
            self.detail = None;
        }
        match self.reel.wake_at() {
            Some(at) => ui.wake_at(at),
            None if !self.reel.is_settled(now) => ui.animate(),
            None => {}
        }
        let moving = [&self.unfold, &self.swap];
        if !self.turn.is_settled(now) || moving.iter().any(|value| !value.is_settled(now)) {
            ui.animate();
        }
        ui.wake_at(cx.next_day());
    }

    fn draw_days(
        &self,
        ui: &mut Ui<'_>,
        cx: &Context<'_>,
        field: Field,
        styles: Styles,
    ) -> Result<()> {
        let dots = cx
            .models
            .planner
            .map(|planner| days::dots_of(planner.agenda));
        let sheet = Sheet {
            field,
            styles,
            today: self.today,
            dots: dots.unwrap_or_default(),
            turn: &self.turn,
        };
        sheet.draw(ui, cx, &self.mark)
    }

    /// Under the strip: the line to type in, and below it what it is read
    /// as, or which calendars there are. The month pushes it away.
    fn draw_under(
        &self,
        ui: &mut Ui<'_>,
        cx: &Context<'_>,
        zones: Zones,
        unfold: Unfold,
    ) -> Result<()> {
        let (Side::Strip, there) = unfold.entry() else {
            return Ok(());
        };
        let Some(planner) = cx.models.planner else {
            return Ok(());
        };
        // Under the largest text the space between gives way before the
        // last line does.
        let spare = zones.under.height() - Typed::height(ui) - text::line(ui, CAPTION);
        let gap = spare.clamp(0.0, ENTRY_GAP);
        let (field, below) = zones.under.split_top(Typed::height(ui), gap);
        let painter = ui.painter();
        painter.translucent(zones.under, there, || {
            self.typed.draw_field(ui, field, cx)?;
            if self.typed.is_empty() {
                sources::draw(ui, below, cx, &planner)
            } else {
                self.typed.draw_preview(ui, below, cx, &planner)
            }
        })
    }

    /// The agenda of the day, or the event that is open in it. In the
    /// month the line to type in stands under it.
    fn draw_agenda(
        &mut self,
        ui: &mut Ui<'_>,
        cx: &Context<'_>,
        zone: Rect,
        unfold: Unfold,
    ) -> Result<()> {
        let day = self.reel.day(cx.env.now);
        let Some(planner) = cx
            .models
            .planner
            .filter(|it| agenda::covers(it.agenda, day))
        else {
            return agenda::loading(ui, zone, cx);
        };
        let mut rest = zone;
        if let (Side::Agenda, there) = unfold.entry() {
            rest = self.draw_foot(ui, cx, &planner, rest, (there, unfold.agenda()))?;
        }
        if let Some(notice) = &planner.notice {
            let (above, place) = rest.split_bottom(notice::height(ui), NOTICE_GAP);
            notice::draw(ui, place, cx, notice)?;
            rest = above;
        }
        let there = self.swap.sample(cx.env.now).value;
        let painter = ui.painter();
        painter.translucent(rest, there, || {
            if let Some(detail) = &self.detail
                && let Some(entry) = detail.which.find(planner.agenda)
            {
                return detail.draw(ui, rest, cx, &planner, entry);
            }
            let now = cx.wall.instant();
            let items = agenda::items(planner.agenda, day, now);
            let is_loading = planner
                .calendars
                .iter()
                .any(|listed| listed.standing == Standing::Loading);
            if items.is_empty() && is_loading {
                return agenda::loading(ui, rest, cx);
            }
            if day == self.today && !items.is_empty() {
                ui.wake_at(cx.next_tick(crate::theme::clock::MINUTE_MS));
            }
            self.list.draw(ui, rest, cx, day, &items)
        })
    }

    /// The line to type in at the foot of the agenda, with what it is
    /// read as above it: how much of it is there, and how much of its
    /// room is taken. Returns the room that is left.
    fn draw_foot(
        &self,
        ui: &mut Ui<'_>,
        cx: &Context<'_>,
        planner: &Planner<'_>,
        rest: Rect,
        (there, taken): (f32, f32),
    ) -> Result<Rect> {
        let (mut above, field) = rest.split_bottom(Typed::height(ui), ENTRY_GAP);
        let painter = ui.painter();
        painter.translucent(rest, there, || self.typed.draw_field(ui, field, cx))?;
        if !self.typed.is_empty() {
            let (left, preview) = above.split_bottom(Typed::preview_height(ui), ENTRY_GAP);
            painter.translucent(rest, there, || {
                self.typed.draw_preview(ui, preview, cx, planner)
            })?;
            above = left;
        }
        // The agenda makes room for it as it grows, not all at once.
        let height = unfold::between(rest.height(), above.height(), taken);
        Ok(Rect::new(rest.left(), rest.top(), rest.width(), height))
    }

    /// Unfolds the strip into the month, or folds it up again, from
    /// wherever it is.
    fn set_open(&mut self, is_open: bool, cx: &Context<'_>) {
        self.is_open = is_open;
        let target = if is_open { 1.0 } else { 0.0 };
        self.unfold
            .retarget(cx.env.now, target, UNFOLD, cx.env.pace);
    }

    /// Shows an event in the place of the agenda, or the agenda again.
    fn show(&mut self, detail: Option<Detail>, cx: &Context<'_>) {
        self.detail = detail;
        self.swap.set(0.0);
        self.swap.retarget(cx.env.now, 1.0, QUICK, cx.env.pace);
    }
}
