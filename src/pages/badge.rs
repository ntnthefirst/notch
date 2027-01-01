//! The tile of an app as a button that goes to that app. Wherever a tile
//! shows, it lifts a little under the pointer and says where it leads.

use crate::geometry::Rect;
use crate::render::{Painter, Result};
use crate::strings::{Lang, Text};
use crate::theme::appicons::{BADGE_LIFT, CORNER_SHARE};
use crate::theme::kit::{CHIP, PRESS_SCALE};
use crate::ui::{Id, Role, Ui};

/// The button on the tile of the element `owner`.
pub(super) const fn id(owner: Id) -> Id {
    owner.child("app")
}

/// What the button is called: "Naar Spotify".
pub(super) fn label(lang: Lang, app: &str) -> String {
    format!("{} {app}", Text::GoToApp.get(lang))
}

/// Records the button `id` on the square `tile` and has `paint` draw the
/// tile, a little larger under the pointer.
pub(super) fn draw(
    ui: &mut Ui<'_>,
    id: Id,
    tile: Rect,
    name: &str,
    paint: impl FnOnce(&Painter<'_>) -> Result<()>,
) -> Result<()> {
    // A tile is smaller than a finger or a shaking hand can hit. What can
    // be pressed reaches up and to the left of it, where every tile has
    // room: on a picture that is the picture itself.
    let side = tile.width().max(CHIP);
    let hit = Rect::new(tile.right() - side, tile.bottom() - side, side, side);
    ui.record(id, Role::Button, hit).name(name).detail(name);
    let levels = ui.levels(id, false);
    let lift = 1.0 + (BADGE_LIFT - 1.0) * levels.hover.clamp(0.0, 1.0);
    let held = 1.0 - (1.0 - PRESS_SCALE) * levels.press.clamp(0.0, 1.0);
    ui.focus_ring(tile, tile.width() * CORNER_SHARE, levels.focus, false);
    let painter = ui.painter();
    painter.scaled(tile.center(), lift * held, || paint(painter))
}
