//! One event in full, in the place of the agenda: what it is, and what
//! can be done with it.

use super::CALENDAR;
use super::agenda::Which;
use super::bar;
use super::effect::{CalendarEffect, Uid};
use super::model::Planner;
use super::words;
use crate::calendar::agenda::{CalendarId, Entry};
use crate::calendar::event::{When, ZoneRef, ZonedTime};
use crate::calendar::join::{self, JoinLink};
use crate::geometry::{Rect, Size};
use crate::icons::Icon;
use crate::pages::layout::Row;
use crate::pages::{Context, Effect, Link, Reply, text};
use crate::render::Result;
use crate::strings::{Lang, Text};
use crate::theme::calendar;
use crate::theme::calendar_page::{BUTTON_GAP, DETAIL_GAP};
use crate::theme::kit::{CONTROL, ICON_BUTTON};
use crate::theme::typography::{BODY, CAPTION};
use crate::ui::{Button, Id, Label, Role, Tone, Ui};

pub(super) const DETAIL: Id = CALENDAR.child("event");
pub(super) const CLOSE: Id = DETAIL.child("close");
pub(super) const JOIN: Id = DETAIL.child("join");
pub(super) const REMIND: Id = DETAIL.child("remind");
pub(super) const EDIT: Id = DETAIL.child("edit");
pub const DELETE: Id = DETAIL.child("delete");
/// What of a repeating event to delete.
pub(super) const ONLY_THIS: Id = DETAIL.child("only-this");
pub(super) const ALL: Id = DETAIL.child("all");
/// The most lines a description takes.
const DESCRIPTION_LINES: u32 = 3;

/// The event that is open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Detail {
    pub(super) which: Which,
    /// Whether it asks what of a repeating event to delete.
    pub(super) is_asking: bool,
}

/// What the page has to do after a click on the event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum After {
    Nothing,
    /// Go back to the agenda.
    Close,
    /// Put the event in the line to type in.
    Edit,
}

impl Detail {
    pub(super) const fn new(which: Which) -> Self {
        Self {
            which,
            is_asking: false,
        }
    }

    pub(super) fn draw(
        &self,
        ui: &mut Ui<'_>,
        rect: Rect,
        cx: &Context<'_>,
        planner: &Planner<'_>,
        entry: &Entry<'_>,
    ) -> Result<()> {
        let event = entry.event;
        let title = title_of(entry, cx.lang);
        ui.group(DETAIL, Role::Group, rect, title, |ui| {
            let (about, foot) = rect.split_bottom(CONTROL, DETAIL_GAP);
            let close = Rect::new(
                about.right() - ICON_BUTTON,
                about.top(),
                ICON_BUTTON,
                ICON_BUTTON,
            );
            let back = Button::new(Text::CalendarBack.get(cx.lang)).faint();
            ui.icon_button(CLOSE, close, back, Icon::Close)?;
            let (words, _) = about.split_right(ICON_BUTTON, BUTTON_GAP);
            draw_words(ui, words, cx, planner, entry, title)?;
            if self.is_asking {
                return draw_question(ui, foot, cx);
            }
            let link = join::find(event);
            draw_actions(ui, foot, cx, planner, entry, link.as_ref())
        })
    }

    /// Answers a click on the element `id` of the event `entry`.
    pub(super) fn act(
        &mut self,
        id: Id,
        planner: &Planner<'_>,
        entry: &Entry<'_>,
        reply: &mut Reply<'_>,
    ) -> After {
        let event = entry.event;
        let uid = Uid::of(entry);
        let ask = |reply: &mut Reply<'_>, effect| reply.ask(Effect::Calendar(effect));
        match id {
            CLOSE if self.is_asking => self.is_asking = false,
            CLOSE => return After::Close,
            JOIN => {
                if let Some(link) = join::find(event) {
                    reply.ask(Effect::OpenLink(Link::to_meeting(&link)));
                }
            }
            _ if !planner.may_change(entry) => {}
            EDIT => return After::Edit,
            DELETE if !event.recurrence.is_empty() => {
                self.is_asking = true;
                reply.kit.interaction_mut().set_focus(None, false);
            }
            DELETE | ALL => {
                ask(reply, CalendarEffect::Delete(uid));
                return After::Close;
            }
            ONLY_THIS => {
                ask(reply, CalendarEffect::Skip(uid, start_of(entry)));
                return After::Close;
            }
            _ => {
                let offers = words::reminders(event.is_all_day()).len();
                let chosen = (0..offers).find(|index| id == REMIND.item(*index as u64));
                if let Some(index) = chosen {
                    let reminder = words::reminder_at(event.is_all_day(), index);
                    ask(reply, CalendarEffect::Remind(uid, reminder));
                }
            }
        }
        After::Nothing
    }
}

/// Which time of a repeating event this is, as the store names it.
fn start_of(entry: &Entry<'_>) -> When {
    if entry.all_day {
        When::Day(entry.local_start.date())
    } else {
        When::Time(ZonedTime {
            local: entry.start.utc(),
            zone: ZoneRef::Utc,
        })
    }
}

fn title_of<'e>(entry: &Entry<'e>, lang: Lang) -> &'e str {
    match entry.event.summary.trim() {
        "" => Text::EventUntitled.get(lang),
        title => title,
    }
}

/// What the calendar is called that the event came from. The user's own
/// events need no telling.
fn calendar_of<'p>(entry: &Entry<'_>, planner: &Planner<'p>) -> &'p str {
    let CalendarId::Subscribed(id) = entry.calendar else {
        return "";
    };
    let mut calendars = planner.calendars.iter();
    let listed = calendars.find(|listed| listed.id == id);
    listed.map_or("", |listed| listed.name.as_str())
}

/// The bar, the title, when it is, where and in which calendar, and what
/// was written with it as far as there is room.
fn draw_words(
    ui: &mut Ui<'_>,
    rect: Rect,
    cx: &Context<'_>,
    planner: &Planner<'_>,
    entry: &Entry<'_>,
    title: &str,
) -> Result<()> {
    let lang = cx.lang;
    let event = entry.event;
    let today = cx.wall.local.date();
    let when = words::when(
        lang,
        cx.regional,
        entry.all_day,
        entry.local_start,
        entry.local_end,
        today,
    );
    let rule = event.recurrence.rule.as_ref();
    let repeats = rule.map_or(String::new(), |rule| {
        words::repeats(lang, cx.regional, rule)
    });
    let calendar = calendar_of(entry, planner);
    let when = words::facts(&[&when, &repeats]);
    let place = words::facts(&[&event.location, calendar]);
    let about = event.description.trim();

    let small = text::line(ui, CAPTION);
    let width = bar::beside(rect).width();
    let lines = if about.is_empty() {
        0
    } else {
        text::lines(ui, about, CAPTION, width, DESCRIPTION_LINES)?
    };
    let row = |is_there: bool, height: f32, gap: f32, rank: u8| {
        if is_there {
            Row::new(height, gap, rank)
        } else {
            Row::NONE
        }
    };
    let rows = [
        Row::new(text::line(ui, BODY), 0.0, 0),
        Row::new(small, 0.0, 1),
        row(!place.is_empty(), small, 0.0, 2),
        row(lines > 0, lines as f32 * small, DETAIL_GAP, 3),
    ];
    let second = |text, tone| Label::new(text).style(CAPTION.tabular()).tone(tone);
    let labels = [
        Label::new(title).style(BODY.strong()),
        second(&when, Tone::Secondary),
        second(&place, Tone::Secondary),
        second(about, Tone::Tertiary).lines(lines.max(1)),
    ];
    let colour = calendar::colour_on(ui.palette(), entry.colour);
    bar::draw(ui, rect, DETAIL, colour, rows, labels)
}

/// The way into the meeting, when to be warned, and at the end changing
/// and deleting. What belongs to a calendar that is only read can only be
/// joined.
fn draw_actions(
    ui: &mut Ui<'_>,
    foot: Rect,
    cx: &Context<'_>,
    planner: &Planner<'_>,
    entry: &Entry<'_>,
    link: Option<&JoinLink>,
) -> Result<()> {
    let lang = cx.lang;
    let mut rest = foot;
    if let Some(link) = link {
        let label = Text::MeetingJoin.get(lang);
        let (place, after) = rest.split_left(ui.button_width(label)?, DETAIL_GAP);
        let button = Button::new(label).detail(link.service().label(lang));
        let now = cx.wall.instant();
        let button = if join::can_join(now, entry.start, entry.end) {
            button.primary()
        } else {
            button
        };
        ui.button(JOIN, place, button)?;
        rest = after;
    }
    if !planner.may_change(entry) {
        return draw_reason(ui, rest, lang, planner, entry);
    }
    let (rest, delete) = rest.split_right(ICON_BUTTON, BUTTON_GAP);
    let (rest, edit) = rest.split_right(ICON_BUTTON, DETAIL_GAP);
    let offers = words::reminders(entry.event.is_all_day());
    let labels: Vec<&str> = offers.iter().map(|(text, _)| text.get(lang)).collect();
    // One that was set some other way is none of these: nothing is marked
    // that is not so.
    let chosen = words::chosen_reminder(entry.event).unwrap_or(labels.len());
    let name = Text::ReminderName.get(lang);
    ui.segmented(REMIND, rest, name, &labels, chosen, false)?;
    let change = Button::new(Text::EventEdit.get(lang));
    ui.icon_button(EDIT, edit, change, Icon::Edit)?;
    let remove = Button::new(Text::EventDelete.get(lang)).danger();
    ui.icon_button(DELETE, delete, remove, Icon::Delete)
}

/// Why an event of the user's online calendar cannot be changed here.
fn draw_reason(
    ui: &mut Ui<'_>,
    rest: Rect,
    lang: Lang,
    planner: &Planner<'_>,
    entry: &Entry<'_>,
) -> Result<()> {
    if !planner.writes(entry.calendar) {
        return Ok(());
    }
    let words = Text::AccountReadOnly.get(lang);
    let small = text::line(ui, CAPTION);
    let fits = (rest.height() / small).floor().max(1.0) as u32;
    let lines = text::lines(ui, words, CAPTION, rest.width(), fits)?;
    let place = rest.centered(Size::new(rest.width(), lines as f32 * small));
    let label = Label::new(words).style(CAPTION).tone(Tone::Tertiary);
    ui.label(place, label.lines(lines).id(DETAIL.child("reason")))?;
    Ok(())
}

/// What of a repeating event to delete.
fn draw_question(ui: &mut Ui<'_>, foot: Rect, cx: &Context<'_>) -> Result<()> {
    let only = Text::EventDeleteOne.get(cx.lang);
    let all = Text::EventDeleteAll.get(cx.lang);
    let (first, rest) = foot.split_left(ui.button_width(only)?, BUTTON_GAP);
    ui.button(ONLY_THIS, first, Button::new(only).danger())?;
    let (second, _) = rest.split_left(ui.button_width(all)?.min(rest.width()), 0.0);
    ui.button(ALL, second, Button::new(all).danger())
}
