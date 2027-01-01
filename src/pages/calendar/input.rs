//! What the user does on the calendar page.

use super::agenda;
use super::detail::{After, Detail};
use super::effect::CalendarEffect;
use super::{Calendar, entry, notice, rail, sheet, sources};
use crate::calendar::agenda::CalendarId;
use crate::calendar::date::Date;
use crate::calendar::join;
use crate::pages::input::Wheel;
use crate::pages::page::Drag;
use crate::pages::{Context, Effect, Link, Reply};
use crate::theme::calendar_page::{DAYS, PAN_NOTCH, WEEKS, WHEEL_REST};
use crate::theme::media::WHEEL_NOTCH;
use crate::ui::{Action, Id, Key, Stroke};

/// The days around the one that is looked at that have to be there
/// before the user gets to them.
const AHEAD: i64 = 45;
/// The days beside the one that is looked at that can be clicked: more
/// than a month shows.
const REACH: i64 = DAYS * WEEKS;

/// The wheel, counted in whole notches: a touchpad sends pieces of one.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Notches {
    left: i32,
    last: f64,
}

impl Notches {
    /// Takes in `delta`, in the units of Windows, and returns the whole
    /// notches it has come to.
    fn take(&mut self, delta: i32, now: f64) -> i32 {
        if now - self.last > WHEEL_REST || self.left.signum() == -delta.signum() {
            self.left = 0;
        }
        self.last = now;
        let sum = self.left.saturating_add(delta);
        self.left = sum % WHEEL_NOTCH;
        sum / WHEEL_NOTCH
    }
}

impl Calendar {
    pub(super) fn acted(&mut self, action: Action, cx: &Context<'_>, reply: &mut Reply<'_>) {
        let id = match action {
            Action::Activate(id) => id,
            Action::Point { id, pointed, .. } if id == entry::FIELD => {
                reply.point_text(id, &mut self.typed.editor, pointed);
                return;
            }
            _ => return,
        };
        if self.act_on_time(id, cx, reply) || self.act_on_entry(id, cx, reply) {
            return;
        }
        let ask = |reply: &mut Reply<'_>, effect| reply.ask(Effect::Calendar(effect));
        match id {
            sources::SOURCES => ask(reply, CalendarEffect::Settings),
            sources::REFRESH => ask(reply, CalendarEffect::Refresh),
            notice::UNDO => ask(reply, CalendarEffect::Undo),
            _ => self.act_on_events(id, cx, reply),
        }
    }

    /// The days and the rail. Returns whether it was one of those.
    fn act_on_time(&mut self, id: Id, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
        let day = self.reel.day(cx.env.now);
        match id {
            rail::TOGGLE => self.set_open(!self.is_open, cx),
            rail::TODAY => self.go(cx.wall.local.date(), cx, reply),
            rail::EARLIER => self.go(day.add_months(-1), cx, reply),
            rail::LATER => self.go(day.add_months(1), cx, reply),
            _ => {
                let mut days = (-REACH..=REACH).map(|by| day.add_days(by));
                let Some(chosen) = days.find(|day| sheet::day_id(*day) == id) else {
                    return false;
                };
                self.go(chosen, cx, reply);
            }
        }
        true
    }

    fn act_on_entry(&mut self, id: Id, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
        match id {
            entry::ADD => self.save(cx, reply),
            entry::TASK => {
                if let Some(planner) = cx.models.planner {
                    self.typed.switch(cx, &planner);
                    // Enter goes on saving.
                    reply
                        .kit
                        .interaction_mut()
                        .set_focus(Some(entry::FIELD), false);
                }
            }
            _ => return false,
        }
        true
    }

    /// The rows of the agenda, and the event that is open.
    fn act_on_events(&mut self, id: Id, cx: &Context<'_>, reply: &mut Reply<'_>) {
        let Some(planner) = cx.models.planner else {
            return;
        };
        if let Some(detail) = &mut self.detail {
            let Some(entry) = detail.which.find(planner.agenda) else {
                return;
            };
            match detail.act(id, &planner, entry, reply) {
                After::Nothing => {}
                After::Close => self.show(None, cx),
                After::Edit => {
                    self.typed.change(entry, cx, &planner);
                    reply
                        .kit
                        .interaction_mut()
                        .set_focus(Some(entry::FIELD), false);
                    self.show(None, cx);
                }
            }
            return;
        }
        let (now, today) = (cx.wall.instant(), cx.wall.local.date());
        let items = agenda::items(planner.agenda, self.reel.day(cx.env.now), today, now);
        let ticked = items.iter().enumerate().find(|(index, item)| {
            agenda::tick_id(*index) == id && item.entry.calendar == CalendarId::Own
        });
        if let Some((_, item)) = ticked {
            let uid = item.entry.event.uid.as_str().into();
            reply.ask(Effect::Calendar(CalendarEffect::Tick(uid)));
            return;
        }
        if id == agenda::JOIN {
            let open = agenda::joinable(&items, now).and_then(|index| items.get(index));
            if let Some(link) = open.and_then(|item| join::find(item.entry.event)) {
                reply.ask(Effect::OpenLink(Link::to_meeting(&link)));
            }
            return;
        }
        let mut rows = items.iter().enumerate();
        if let Some((_, item)) = rows.find(|(index, _)| agenda::event_id(*index) == id) {
            let which = agenda::Which::of(item.entry);
            self.show(Some(Detail::new(which)), cx);
        }
    }

    /// Goes to `day`, and has the days around it made ready.
    fn go(&mut self, day: Date, cx: &Context<'_>, reply: &mut Reply<'_>) {
        if self.detail.is_some() && day != self.reel.day(cx.env.now) {
            self.show(None, cx);
        }
        self.reel.go(day, cx.env.now, cx.env.pace);
        self.look(cx, reply);
    }

    /// Asks for other days when those that are ready end nearby.
    fn look(&self, cx: &Context<'_>, reply: &mut Reply<'_>) {
        let Some(planner) = cx.models.planner else {
            return;
        };
        let day = self.reel.day(cx.env.now);
        let covers = |day| agenda::covers(planner.agenda, day);
        if !covers(day.add_days(-AHEAD)) || !covers(day.add_days(AHEAD)) {
            reply.ask(Effect::Calendar(CalendarEffect::Look(day)));
        }
    }

    /// Saves what is typed and shows it on its day.
    fn save(&mut self, cx: &Context<'_>, reply: &mut Reply<'_>) {
        let Some(planner) = cx.models.planner else {
            return;
        };
        if let Some((effect, day)) = self.typed.finish(cx, &planner) {
            reply.ask(Effect::Calendar(effect));
            self.go(day, cx, reply);
        }
    }

    pub(super) fn key(&mut self, stroke: Stroke, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
        if reply.kit.interaction().focused() == Some(entry::FIELD) {
            if reply.type_key(entry::FIELD, &mut self.typed.editor, stroke) {
                return true;
            }
            if stroke.key == Key::Enter {
                self.save(cx, reply);
                return true;
            }
            if stroke.key == Key::Escape && self.typed.is_in_use() {
                self.typed.clear();
                return true;
            }
        }
        if stroke.key != Key::Escape {
            return false;
        }
        // Escape puts away one thing at a time, and with nothing left to
        // put away it closes the panel.
        if let Some(detail) = &mut self.detail {
            if detail.is_asking {
                detail.is_asking = false;
            } else {
                self.show(None, cx);
            }
        } else if self.is_open {
            self.set_open(false, cx);
        } else {
            return false;
        }
        true
    }

    /// The wheel moves the days under it, and scrolls the agenda.
    pub(super) fn wheel(&mut self, wheel: Wheel, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
        if wheel.at.x < self.days.left() {
            return self.leaf(wheel, cx, reply);
        }
        if !self.days.contains(wheel.at) {
            return self.detail.is_none() && wheel.scroll(self.list.scroll(), cx);
        }
        if self.is_open {
            return self.leaf(wheel, cx, reply);
        }
        let delta = forward(wheel);
        if delta == 0 {
            return false;
        }
        let now = cx.env.now;
        if delta % WHEEL_NOTCH == 0 {
            // A wheel with notches: a day for each.
            let days = i64::from(delta / WHEEL_NOTCH);
            self.go(self.reel.day(now).add_days(days), cx, reply);
        } else {
            self.reel
                .pan(delta as f32 / WHEEL_NOTCH as f32 * PAN_NOTCH, now);
            self.look(cx, reply);
        }
        true
    }

    /// A notch of the wheel is a month.
    fn leaf(&mut self, wheel: Wheel, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
        let months = self.notches.take(forward(wheel), cx.env.now);
        if months != 0 {
            let day = self.reel.day(cx.env.now);
            self.go(day.add_months(months), cx, reply);
        }
        true
    }

    /// The mouse pulls the strip along.
    pub(super) fn dragged(&mut self, drag: Drag, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
        let (now, pace) = (cx.env.now, cx.env.pace);
        match drag {
            Drag::Begin { from } => {
                if self.is_open || !self.days.contains(from) {
                    return false;
                }
                self.reel.grab(now);
            }
            Drag::Move { by } => self.reel.drag(by),
            Drag::End { velocity } => self.reel.release(-velocity, now, pace),
        }
        self.look(cx, reply);
        true
    }
}

/// How far the wheel went into the future: down, or to the right.
const fn forward(wheel: Wheel) -> i32 {
    if wheel.is_sideways() {
        wheel.dx
    } else {
        -wheel.dy
    }
}

#[cfg(test)]
mod notch_tests {
    use super::*;

    #[test]
    fn pieces_of_a_notch_add_up_to_whole_ones() {
        let mut notches = Notches::default();
        let taken: i32 = (0..8).map(|_| notches.take(WHEEL_NOTCH / 4, 0.0)).sum();
        assert_eq!(taken, 2);
        assert_eq!(notches.take(-3 * WHEEL_NOTCH, 0.0), -3);
    }

    #[test]
    fn a_new_movement_or_another_way_starts_counting_anew() {
        let mut notches = Notches::default();
        assert_eq!(notches.take(WHEEL_NOTCH - 1, 0.0), 0);
        assert_eq!(notches.take(1, WHEEL_REST * 2.0), 0);
        assert_eq!(notches.take(WHEEL_NOTCH - 2, WHEEL_REST * 2.0), 0);
        assert_eq!(notches.take(-1, WHEEL_REST * 2.0), 0);
        assert_eq!(notches.take(1 - WHEEL_NOTCH, WHEEL_REST * 2.0), -1);
    }
}
