//! The right zone: what the chosen app said, and below it what can be done
//! with it.

use super::super::context::Context;
use super::super::format;
use super::super::text;
use super::{
    Choice, LINES_AREA, NOTIFICATIONS, Notifications, NotificationsEffect, NotificationsState,
    privacy, privacy_place,
};
use crate::geometry::Rect;
use crate::icons::Icon;
use crate::notifications::{Group, Line, Lines};
use crate::render::Result;
use crate::strings::{Lang, Text};
use crate::theme::clock::MINUTE_MS;
use crate::theme::kit::{CONTROL, ICON_BUTTON, ROW_TALL, SPACE};
use crate::theme::typography::{BODY, CAPTION};
use crate::ui::{Button, Id, Label, Role, Row, Scroll, Status, Symbol, Tone, Ui};

const LINES: Id = NOTIFICATIONS.child("lines");
pub(super) const LINE: Id = NOTIFICATIONS.child("line");
pub(super) const OPEN: Id = NOTIFICATIONS.child("open");
pub(super) const MUTE: Id = NOTIFICATIONS.child("mute");
pub(super) const UNMUTE: Id = NOTIFICATIONS.child("unmute");
pub(super) const CLEAR: Id = NOTIFICATIONS.child("clear");
pub(super) const DETAIL: Id = NOTIFICATIONS.child("detail");
pub(super) const TROUBLE: Id = NOTIFICATIONS.child("trouble");

/// How long ago something arrived: "nu", "12 min", "2 u".
pub(super) fn age(lang: Lang, ms: u64) -> String {
    if ms < MINUTE_MS {
        Text::TimeNow.get(lang).to_owned()
    } else {
        format::remaining_minutes(lang, ms - ms % MINUTE_MS)
    }
}

impl Notifications {
    pub(super) fn draw_chosen(
        &mut self,
        ui: &mut Ui<'_>,
        zone: Rect,
        cx: &Context<'_>,
        state: &NotificationsState<'_>,
        groups: &[Group<'_>],
        chosen: &Choice,
    ) -> Result<()> {
        let (top, bottom) = zone.split_bottom(CONTROL, SPACE);
        match chosen {
            Choice::Muted(key) => {
                let app = state.muted.iter().find(|app| app.key == *key);
                let name = app.map_or("", |app| app.name.as_str());
                let title = format!("{}: {name}", Text::NotificationsMutedTitle.get(cx.lang));
                let hint = Text::NotificationsMutedHint.get(cx.lang);
                let status = Status::empty(&title, hint).icon(Icon::BellOff, Tone::Tertiary);
                ui.status(DETAIL, top, status)?;
                let label = Text::NotificationsUnmute.get(cx.lang);
                let width = ui
                    .button_width(label)?
                    .min(bottom.width() - CONTROL - SPACE);
                let button = Rect::new(bottom.left(), bottom.top(), width, bottom.height());
                ui.button(UNMUTE, button, Button::new(label).primary())?;
                privacy(ui, privacy_place(zone), cx, state)
            }
            Choice::App(key) => {
                let Some(group) = groups.iter().find(|group| group.key == key) else {
                    return Ok(());
                };
                match &group.lines {
                    Lines::Shown(lines) => self.said(ui, top, cx, group, lines)?,
                    Lines::Hidden => hidden(ui, top, cx, group)?,
                }
                actions(ui, bottom, cx, state)?;
                privacy(ui, privacy_place(zone), cx, state)
            }
        }
    }

    /// The notifications of one app, newest first.
    fn said(
        &mut self,
        ui: &mut Ui<'_>,
        zone: Rect,
        cx: &Context<'_>,
        group: &Group<'_>,
        lines: &[Line<'_>],
    ) -> Result<()> {
        let words = text::line(ui, BODY) + text::line(ui, CAPTION);
        let height = ROW_TALL.max(words + SPACE);
        let length = lines.len() as f32 * height;
        let now = cx.wall.unix_ms;
        let mut scroll: Scroll = std::mem::take(&mut self.lines);
        let name = group.app_name;
        let drawn = ui.scroll_area(
            LINES_AREA,
            zone,
            name,
            &mut scroll,
            length,
            |ui, content| {
                ui.group(LINES, Role::List, content, name, |ui| {
                    for (index, line) in lines.iter().enumerate() {
                        let top = content.top() + index as f32 * height;
                        let rect = Rect::new(content.left(), top, content.width(), height);
                        let title = match line.title.as_str() {
                            "" => name,
                            title => title,
                        };
                        let body = line.body.as_str();
                        let ago = age(cx.lang, now.saturating_sub(line.arrived_unix_ms));
                        let row = Row::new(title).subtitle(body).value(&ago).detail(body);
                        ui.row(LINE.item(line.id), rect, row)?;
                    }
                    Ok(())
                })
            },
        );
        let ids = lines.iter().map(|line| LINE.item(line.id));
        self.reveal(ui, ids, height, &mut scroll, cx);
        self.lines = scroll;
        ui.wake_at(cx.next_tick(MINUTE_MS));
        drawn
    }

    /// Scrolls the row the keyboard just came to into view.
    pub(super) fn reveal(
        &mut self,
        ui: &mut Ui<'_>,
        ids: impl Iterator<Item = Id>,
        height: f32,
        scroll: &mut Scroll,
        cx: &Context<'_>,
    ) {
        let focused = ids.enumerate().find(|(_, id)| ui.pointing(*id).ring);
        if let Some((index, id)) = focused {
            if self.revealed != Some(id) {
                self.revealed = Some(id);
                let top = index as f32 * height;
                scroll.reveal(top, top + height, cx.env.now, cx.env.pace);
                ui.animate();
            }
        }
    }

    /// What `id` asks about the app the right zone showed, as long as that
    /// app is still there.
    pub(super) fn about_chosen(
        &self,
        id: Id,
        state: &NotificationsState<'_>,
    ) -> Option<NotificationsEffect> {
        match self.drawn.as_ref()? {
            Choice::Muted(key) => (id == UNMUTE).then(|| NotificationsEffect::Mute {
                app: key.clone(),
                muted: false,
            }),
            Choice::App(key) => {
                let groups = state.center.groups();
                let group = groups.iter().find(|group| group.key == key)?;
                let line = match &group.lines {
                    Lines::Shown(lines) => lines.iter().any(|line| LINE.item(line.id) == id),
                    Lines::Hidden => false,
                };
                if id == OPEN || line {
                    Some(NotificationsEffect::Open(group.app_id.to_owned()))
                } else if id == MUTE {
                    Some(NotificationsEffect::Mute {
                        app: key.clone(),
                        muted: true,
                    })
                } else {
                    (id == CLEAR).then(|| NotificationsEffect::Clear(key.clone()))
                }
            }
        }
    }
}

/// In the place of what was said while content is hidden: how much.
fn hidden(ui: &mut Ui<'_>, zone: Rect, cx: &Context<'_>, group: &Group<'_>) -> Result<()> {
    let noun = if group.count == 1 {
        Text::NotificationOne
    } else {
        Text::NotificationMany
    };
    let count = format!("{} {}", group.count, noun.get(cx.lang));
    let title = Text::NotificationsHidden.get(cx.lang);
    let status = Status::empty(title, &count).icon(Icon::EyeOff, Tone::Tertiary);
    ui.status(DETAIL, zone, status)
}

/// Open the app, mute it, clear it; and beside those why something did not
/// work.
fn actions(
    ui: &mut Ui<'_>,
    row: Rect,
    cx: &Context<'_>,
    state: &NotificationsState<'_>,
) -> Result<()> {
    let label = Text::NotificationsOpen.get(cx.lang);
    // The three icon buttons keep their room.
    let room = row.width() - 3.0 * (ICON_BUTTON + SPACE);
    let width = ui.button_width(label)?.min(room);
    let (open, rest) = row.split_left(width, SPACE);
    ui.button(OPEN, open, Button::new(label).primary())?;
    let (mute, rest) = rest.split_left(ICON_BUTTON, SPACE);
    let name = Text::NotificationsMute.get(cx.lang);
    ui.icon_button(MUTE, mute, Button::new(name), Symbol::Icon(Icon::BellOff))?;
    let (clear, rest) = rest.split_left(ICON_BUTTON, SPACE);
    let name = Text::NotificationsClear.get(cx.lang);
    ui.icon_button(CLEAR, clear, Button::new(name), Symbol::Icon(Icon::Delete))?;
    if let Some(trouble) = state.trouble {
        let (words, _) = rest.split_right(ICON_BUTTON, SPACE);
        let sentence = trouble.sentence(cx.lang);
        let warning = Label::new(&sentence)
            .style(text::frame(ui, CAPTION))
            .tone(Tone::Warning)
            .id(TROUBLE);
        ui.label(words, warning)?;
    }
    Ok(())
}
