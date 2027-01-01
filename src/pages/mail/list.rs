//! The left zone: the messages, with a dot before those that were not
//! read, who sent them, about what, and how long ago.

use super::MAIL;
use super::model::{Listed, MailModel};
use super::row_id;
use crate::calendar::date::{DateTime, Timestamp};
use crate::geometry::Rect;
use crate::pages::context::Context;
use crate::pages::{format, text};
use crate::render::Result;
use crate::strings::Text;
use crate::theme::mail::{MAIL_ROW, MAIL_ROW_PAD, UNREAD_DOT};
use crate::theme::typography::{BODY, CAPTION};
use crate::ui::{Id, Role, Row, Scroll, Ui};

const AREA: Id = MAIL.child("list");
pub(super) const ROWS: Id = MAIL.child("rows");

/// Seconds in a minute, an hour and a day.
const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
/// How many days back a message goes by the day of the week.
const WEEK_DAYS: i64 = 6;

/// Where the list is scrolled to, and the row it last brought into view.
#[derive(Debug, Default)]
pub(super) struct List {
    pub(super) scroll: Scroll,
    /// Where the list was drawn, for the wheel to know it is over it.
    pub(super) area: Option<Rect>,
    in_view: Option<(Id, usize)>,
}

/// What the clock on the wall showed when `at` was, by its distance to
/// UTC now. Around a change to summer time that is an hour off, which a
/// date in a list can have.
pub(super) fn local(at: Timestamp, cx: &Context<'_>) -> DateTime {
    let ahead = cx.wall.local.since(cx.wall.instant().utc());
    at.utc().plus(ahead)
}

/// How long ago a message came, as short as it can be said.
pub(super) fn age(at: Timestamp, cx: &Context<'_>) -> String {
    let ago = cx.wall.instant().since(at).as_seconds();
    if ago < MINUTE {
        return Text::MailNow.get(cx.lang).to_owned();
    }
    if ago < HOUR {
        return format!("{} {}", ago / MINUTE, Text::MailMinutes.get(cx.lang));
    }
    let then = local(at, cx);
    let days = cx
        .wall
        .local
        .date()
        .midnight()
        .since(then.date().midnight());
    match days.as_seconds() / (24 * HOUR) {
        0 => format::clock(cx.regional, then.time()),
        1..=WEEK_DAYS => format::weekday_short(cx.lang, then.date().weekday()).to_owned(),
        _ => format::day_month(cx.lang, cx.regional, then.date()),
    }
}

/// The name of the sender, which a message may leave out.
pub(super) fn sender<'a>(message: &'a Listed, cx: &Context<'_>) -> &'a str {
    match message.summary.from.as_str() {
        "" => Text::MailNoSender.get(cx.lang),
        from => from,
    }
}

pub(super) fn subject<'a>(message: &'a Listed, cx: &Context<'_>) -> &'a str {
    match message.summary.subject.as_str() {
        "" => Text::MailNoSubject.get(cx.lang),
        subject => subject,
    }
}

impl List {
    pub(super) fn draw(
        &mut self,
        ui: &mut Ui<'_>,
        room: Rect,
        mail: &MailModel<'_>,
        cx: &Context<'_>,
    ) -> Result<()> {
        let rows = mail.messages;
        let lines = text::line(ui, BODY) + text::line(ui, CAPTION);
        let height = MAIL_ROW.max(lines + MAIL_ROW_PAD);
        self.area = Some(room);
        let (now, pace) = (cx.env.now, cx.env.pace);
        let length = height * rows.len() as f32;
        self.scroll.set_extent(length, room.height(), now, pace);
        self.reveal(ui, mail, height, cx);
        let name = Text::MailList.get(cx.lang);
        // The rows in view and one more on each side, so there is always
        // one for the arrow keys to go to.
        let first = ((self.scroll.offset(now) / height) as usize).saturating_sub(1);
        let count = (room.height() / height) as usize + 3;
        ui.scroll_area(AREA, room, name, &mut self.scroll, length, |ui, content| {
            ui.group(ROWS, Role::List, content, name, |ui| {
                for (index, message) in rows.iter().enumerate().skip(first).take(count) {
                    let top = content.top() + height * index as f32;
                    let rect = Rect::new(content.left(), top, content.width(), height);
                    row(ui, rect, message, (index, rows.len()), mail, cx)?;
                }
                Ok(())
            })
        })
    }

    /// Scrolls to the row the keyboard is on, or else to the open message
    /// when another one was opened.
    fn reveal(&mut self, ui: &Ui<'_>, mail: &MailModel<'_>, height: f32, cx: &Context<'_>) {
        let ids = || mail.messages.iter().map(|message| row_id(message.key));
        let walked = ids().find(|id| ui.pointing(*id).ring);
        let target = walked.or_else(|| mail.open.map(|(key, _)| row_id(key)));
        let index = ids().position(|id| Some(id) == target);
        let at = target.zip(index);
        if at == self.in_view {
            return;
        }
        if let Some(index) = index {
            let top = height * index as f32;
            self.scroll
                .reveal(top, top + height, cx.env.now, cx.env.pace);
        }
        self.in_view = at;
    }
}

fn row(
    ui: &mut Ui<'_>,
    rect: Rect,
    message: &Listed,
    (index, count): (usize, usize),
    mail: &MailModel<'_>,
    cx: &Context<'_>,
) -> Result<()> {
    let age = age(message.summary.received, cx);
    let selected = mail.open.is_some_and(|(key, _)| key == message.key);
    let row = Row::new(sender(message, cx))
        .subtitle(subject(message, cx))
        .value(&age)
        .selected(selected)
        .leading(UNREAD_DOT)
        .position(index, count);
    let slots = ui.row(row_id(message.key), rect, row)?;
    if message.summary.unread {
        let center = slots.leading.center();
        let palette = ui.palette();
        // In a contrast theme the accent does not stand out on the colour
        // of a selected row, and its text does.
        let on_text = selected && palette.ink_active.is_some();
        let color = if on_text {
            palette.on_tint
        } else {
            palette.accent
        };
        ui.painter().fill_circle(center, UNREAD_DOT / 2.0, color);
    }
    Ok(())
}
