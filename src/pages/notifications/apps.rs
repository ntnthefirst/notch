//! The left zone: one row per app with notifications, and after them the
//! muted apps.

use super::super::context::Context;
use super::super::text;
use super::{APPS_AREA, Choice, NOTIFICATIONS, Notifications, NotificationsState};
use crate::appicons::{self, Tile};
use crate::geometry::{Rect, Size};
use crate::goto;
use crate::icons::Icon;
use crate::notifications::Group;
use crate::pages::badge;
use crate::render::Painter;
use crate::render::Result;
use crate::strings::Text;
use crate::theme::kit::{ROW, SPACE};
use crate::theme::notifications::APP_TILE;
use crate::theme::typography::BODY;
use crate::ui::{Id, Role, Row, Ui};

const APPS: Id = NOTIFICATIONS.child("apps");
pub(super) const APP: Id = NOTIFICATIONS.child("app");
pub(super) const MUTED: Id = NOTIFICATIONS.child("muted");

impl Notifications {
    pub(super) fn draw_apps(
        &mut self,
        ui: &mut Ui<'_>,
        zone: Rect,
        cx: &Context<'_>,
        state: &NotificationsState<'_>,
        groups: &[Group<'_>],
        chosen: &Choice,
    ) -> Result<()> {
        let height = ROW.max(text::line(ui, BODY) + SPACE);
        let count = groups.len() + state.muted.len();
        let name = Text::NotificationsApps.get(cx.lang);
        let mut scroll = std::mem::take(&mut self.apps);
        let length = count as f32 * height;
        let drawn = ui.scroll_area(APPS_AREA, zone, name, &mut scroll, length, |ui, content| {
            ui.group(APPS, Role::List, content, name, |ui| {
                let row_at = |index: usize| {
                    let top = content.top() + index as f32 * height;
                    Rect::new(content.left(), top, content.width(), height)
                };
                for (index, group) in groups.iter().enumerate() {
                    let id = APP.child(group.key);
                    let selected = matches!(chosen, Choice::App(key) if key == group.key);
                    let count = group.count.to_string();
                    let row = Row::new(group.app_name)
                        .leading(APP_TILE)
                        .value(&count)
                        .selected(selected);
                    let slots = ui.row(id, row_at(index), row)?;
                    let tile = state.tiles.iter().find(|(key, _)| key == group.key);
                    let tile = tile.map_or(&Tile::Generic, |(_, tile)| tile);
                    let square = slots.leading.centered(Size::new(APP_TILE, APP_TILE));
                    let light = ui.palette().is_light();
                    let paint = |painter: &Painter<'_>| {
                        appicons::paint(painter, tile, square.origin, APP_TILE, light)
                    };
                    // The button lies on the row, so the row comes first.
                    if goto::reachable(group.app_id, cx.models.windows) {
                        let name = badge::label(cx.lang, group.app_name);
                        badge::draw(ui, badge::id(id), ui.snap_rect(square), &name, paint)?;
                    } else {
                        paint(ui.painter())?;
                    }
                }
                for (index, app) in state.muted.iter().enumerate() {
                    let selected = matches!(chosen, Choice::Muted(key) if *key == app.key);
                    let row = Row::new(&app.name)
                        .icon(Icon::BellOff)
                        .leading(APP_TILE)
                        .selected(selected);
                    ui.row(MUTED.child(&app.key), row_at(groups.len() + index), row)?;
                }
                Ok(())
            })
        });
        let ids = groups
            .iter()
            .map(|group| APP.child(group.key))
            .chain(state.muted.iter().map(|app| MUTED.child(&app.key)));
        self.reveal(ui, ids, height, &mut scroll, cx);
        self.apps = scroll;
        drawn
    }

    /// The app whose tile `id` is, by the id that opens it.
    pub(super) fn tile_of(id: Id, state: &NotificationsState<'_>) -> Option<String> {
        let groups = state.center.groups();
        let group = groups
            .iter()
            .find(|group| badge::id(APP.child(group.key)) == id)?;
        Some(group.app_id.to_owned())
    }

    /// Takes over the app whose row was used. Returns whether `id` is one.
    pub(super) fn pick(&mut self, id: Id, state: &NotificationsState<'_>) -> bool {
        let groups = state.center.groups();
        let app = groups.iter().find(|group| APP.child(group.key) == id);
        let muted = state.muted.iter().find(|app| MUTED.child(&app.key) == id);
        let picked = app
            .map(|group| Choice::App(group.key.to_owned()))
            .or_else(|| muted.map(|app| Choice::Muted(app.key.clone())));
        let Some(picked) = picked else {
            return false;
        };
        if self.chosen.as_ref() != Some(&picked) {
            self.lines = Default::default();
        }
        self.chosen = Some(picked);
        true
    }
}
