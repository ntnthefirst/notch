//! The line in which an event is typed the way someone would say it, and
//! under it what the line was read as, before anything is saved.

use std::fmt;

use super::CALENDAR;
use super::bar;
use super::effect::{CalendarEffect, Uid};
use super::model::Planner;
use super::unfold::between;
use super::words;
use crate::calendar::agenda::{CalendarId, Entry};
use crate::calendar::date::Date;
use crate::calendar::entry::{self, Context as Reader};
use crate::calendar::event::EventTime;
use crate::calendar::store::{Draft, OWN_COLOUR};
use crate::edit::{Editor, Mode};
use crate::geometry::Rect;
use crate::icons::Icon;
use crate::pages::layout::Row;
use crate::pages::{Context, text};
use crate::render::Result;
use crate::strings::{Lang, Text};
use crate::theme::calendar;
use crate::theme::calendar_page::{ENTRY_GAP, FIELD as FIELD_HEIGHT};
use crate::theme::kit::{CHIP, ICON_BUTTON, ROW_GAP};
use crate::theme::typography::{BODY, CAPTION};
use crate::ui::{Button, Field, Id, Label, Role, Tone, Ui};

pub const FIELD: Id = CALENDAR.child("entry");
pub(super) const ADD: Id = CALENDAR.child("add");
pub(super) const PREVIEW: Id = CALENDAR.child("preview");
/// Says whether what is typed is a to-do or an event.
pub const TASK: Id = CALENDAR.child("todo");

/// Where the line and what it is read as stand under the agenda.
#[derive(Clone, Copy, Debug)]
pub(super) struct Foot {
    preview: Option<Rect>,
    field: Rect,
}

/// An event that is being changed by typing it again.
#[derive(Clone)]
struct Changing {
    uid: Uid,
    /// The event as it was, and what the line it started as is read as.
    /// What the line cannot say, or was left as it is, stays as it was.
    before: Draft,
    line: Draft,
}

pub(super) struct Typed {
    pub(super) editor: Editor,
    changing: Option<Changing>,
    /// What the user said it is with the switch, over what the line says.
    task: Option<bool>,
}

impl Default for Typed {
    fn default() -> Self {
        Self {
            editor: Editor::new(Mode::SingleLine),
            changing: None,
            task: None,
        }
    }
}

/// Leaves out what is typed.
impl fmt::Debug for Typed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Typed")
            .field("empty", &self.editor.is_empty())
            .field("changing", &self.changing.is_some())
            .finish_non_exhaustive()
    }
}

/// What a line is read against now.
fn reader(cx: &Context<'_>, planner: &Planner<'_>) -> Reader {
    Reader {
        now: cx.wall.local,
        zone: planner.zone.clone(),
        order: planner.order,
    }
}

impl Typed {
    pub(super) fn is_empty(&self) -> bool {
        self.editor.text().trim().is_empty()
    }

    /// Whether Escape has something to put away here.
    pub(super) fn is_in_use(&self) -> bool {
        !self.editor.is_empty() || self.changing.is_some()
    }

    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }

    /// Starts to change an event: the line someone would type to get it.
    pub(super) fn change(&mut self, entry: &Entry<'_>, cx: &Context<'_>, planner: &Planner<'_>) {
        let event = entry.event;
        let line = words::line_of(cx.lang, cx.regional, event);
        self.editor.set_text(&line);
        self.changing = Some(Changing {
            uid: Uid::of(entry),
            before: Draft::of(event),
            line: entry::read(&line, &reader(cx, planner)).draft,
        });
    }

    /// What the line says, with what it leaves out of an event that is
    /// being changed.
    pub(super) fn draft(&self, cx: &Context<'_>, planner: &Planner<'_>) -> Draft {
        let line = self.editor.text();
        let typed = entry::read_as(line, &reader(cx, planner), self.task).draft;
        let Some(changing) = &self.changing else {
            return typed;
        };
        let before = changing.before.clone();
        let keep = |typed: String, line: &str, before: String| {
            if typed == line { before } else { typed }
        };
        Draft {
            summary: keep(typed.summary, &changing.line.summary, before.summary),
            location: keep(typed.location, &changing.line.location, before.location),
            description: before.description,
            time: if typed.time == changing.line.time {
                before.time
            } else {
                typed.time
            },
            rule: typed.rule.or(before.rule),
            reminders: before.reminders,
            // A to-do that was ticked stays ticked.
            task: typed
                .task
                .filter(|_| self.can_be_todo())
                .map(|task| before.task.unwrap_or(task)),
        }
    }

    /// Whether it can be a to-do: an event in a calendar of an account
    /// stays one, because there is no place for to-dos there.
    fn can_be_todo(&self) -> bool {
        let uid = self.changing.as_ref().map(|changing| &changing.uid);
        uid.is_none_or(|uid| uid.calendar() == CalendarId::Own)
    }

    /// The switch: a to-do becomes an event, and the other way round.
    pub(super) fn switch(&mut self, cx: &Context<'_>, planner: &Planner<'_>) {
        self.task = Some(self.draft(cx, planner).task.is_none());
    }

    /// What to save, and the day it is on. `None` while the line does not
    /// say what it is about.
    pub(super) fn finish(
        &mut self,
        cx: &Context<'_>,
        planner: &Planner<'_>,
    ) -> Option<(CalendarEffect, Date)> {
        let draft = self.draft(cx, planner);
        if draft.summary.trim().is_empty() {
            return None;
        }
        let day = words::first_day(&draft.time);
        let effect = match self.changing.take() {
            Some(changing) => CalendarEffect::Change(changing.uid, Box::new(draft)),
            None => CalendarEffect::Add(Box::new(draft)),
        };
        self.clear();
        Some((effect, day))
    }

    /// How high the line is: large text makes it grow.
    pub(super) fn height(ui: &Ui<'_>) -> f32 {
        text::line(ui, BODY).max(FIELD_HEIGHT)
    }

    /// The line itself.
    pub(super) fn draw_field(&self, ui: &mut Ui<'_>, rect: Rect, cx: &Context<'_>) -> Result<()> {
        let name = Text::EntryName.get(cx.lang);
        let example = Text::EntryExample.get(cx.lang);
        let field = Field::new(name, &self.editor).placeholder(example);
        ui.text_field(FIELD, rect, &field)
    }

    /// The room at the foot of the agenda for the line and what it is read
    /// as, and the room left above it. The agenda makes way for it as it
    /// grows, not all at once: `taken` is how far it has.
    pub(super) fn foot(&self, ui: &Ui<'_>, rect: Rect, taken: f32) -> (Rect, Foot) {
        let (mut above, field) = rect.split_bottom(Self::height(ui), ENTRY_GAP);
        let mut preview = None;
        if !self.is_empty() {
            let (left, place) = above.split_bottom(Self::preview_height(ui), ENTRY_GAP);
            above = left;
            preview = Some(place);
        }
        let height = between(rect.height(), above.height(), taken);
        let above = Rect::new(rect.left(), rect.top(), rect.width(), height);
        (above, Foot { preview, field })
    }

    pub(super) fn draw_foot(
        &self,
        ui: &mut Ui<'_>,
        foot: Foot,
        cx: &Context<'_>,
        planner: &Planner<'_>,
    ) -> Result<()> {
        if let Some(place) = foot.preview {
            self.draw_preview(ui, place, cx, planner)?;
        }
        self.draw_field(ui, foot.field, cx)
    }

    /// How high the preview is.
    fn preview_height(ui: &Ui<'_>) -> f32 {
        text::line(ui, BODY) + 2.0 * text::line(ui, CAPTION)
    }

    /// What the line is read as, drawn as the event it will be, with the
    /// button that saves it.
    pub(super) fn draw_preview(
        &self,
        ui: &mut Ui<'_>,
        rect: Rect,
        cx: &Context<'_>,
        planner: &Planner<'_>,
    ) -> Result<()> {
        let lang = cx.lang;
        let draft = self.draft(cx, planner);
        let title = draft.summary.trim();
        let is_named = !title.is_empty();
        let shown = if is_named {
            title
        } else {
            Text::EntryNoTitle.get(lang)
        };
        let today = cx.wall.local.date();
        let is_task = draft.task.is_some();
        // A to-do without a time is for its day: "all day" says nothing.
        let when = match &draft.time {
            EventTime::AllDay { start, .. } if is_task => {
                words::day(lang, cx.regional, *start, today)
            }
            time => words::when_typed(lang, cx.regional, time, today),
        };
        let rule = draft.rule.as_ref();
        let repeats = rule.map_or(String::new(), |rule| {
            words::repeats(lang, cx.regional, rule)
        });
        let mut more = words::facts(&[&repeats, &draft.location]);
        let task = Text::TaskName.get(lang);
        let mut when = words::facts(&[if is_task { task } else { "" }, &when]);

        let (about, button) = rect.split_right(ICON_BUTTON, ENTRY_GAP);
        let (about, switch) = if self.can_be_todo() {
            about.split_right(ui.chip_width(task)?, ENTRY_GAP)
        } else {
            (about, Rect::EMPTY)
        };
        // On a clock of 12 hours the times may not fit behind the day. They
        // go first then: a time without its AM or PM says the wrong thing.
        if cx.regional.clock.twelve
            && let EventTime::Timed { start, end } = &draft.time
            && start.local.date() == end.local.date()
            && text::width(ui, &when, CAPTION.tabular())? > about.width() - 2.0 * ROW_GAP
        {
            let day = words::day(lang, cx.regional, start.local.date(), today);
            more = words::facts(&[&day, &more]);
            when = words::time_or_span(cx.regional, start.local.time(), end.local.time());
        }
        let small = text::line(ui, CAPTION);
        let third = if more.is_empty() {
            Row::NONE
        } else {
            Row::new(small, 0.0, 2)
        };
        // With room for one line it says when: the title stands in the
        // field above.
        let rows = [
            Row::new(text::line(ui, BODY), 0.0, 1),
            Row::new(small, 0.0, 0),
            third,
        ];
        let tone = if is_named {
            Tone::Primary
        } else {
            Tone::Tertiary
        };
        let second = |text| {
            let label = Label::new(text).style(CAPTION.tabular());
            label.tone(Tone::Secondary)
        };
        let labels = [
            Label::new(shown).style(BODY.strong()).tone(tone),
            second(&when),
            second(&more),
        ];
        let name = Text::EntryPreview.get(lang);
        let colour = calendar::colour_on(ui.palette(), OWN_COLOUR);
        ui.group(PREVIEW, Role::Group, about, name, |ui| {
            bar::draw(ui, about, PREVIEW, colour, rows, labels)
        })?;
        if self.can_be_todo() {
            let top = switch.top() + (ICON_BUTTON - CHIP) / 2.0;
            let switch = Rect::new(switch.left(), top, switch.width(), CHIP);
            ui.chip(TASK, switch, task, is_task, false)?;
        }
        self.draw_save(ui, button, lang, is_named)
    }

    /// The button that saves it, once it has a name.
    fn draw_save(&self, ui: &mut Ui<'_>, rect: Rect, lang: Lang, is_named: bool) -> Result<()> {
        let place = Rect::new(rect.left(), rect.top(), ICON_BUTTON, ICON_BUTTON);
        let (label, icon) = if self.changing.is_some() {
            (Text::EntrySave, Icon::Check)
        } else {
            (Text::EntryAdd, Icon::Add)
        };
        let save = Button::new(label.get(lang)).primary().disabled(!is_named);
        ui.icon_button(ADD, place, save, icon)
    }
}
