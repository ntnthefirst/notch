//! The two buttons at the right end of the band: the settings, and the
//! pin that keeps the small notch on screen. They speak the language of
//! the page switcher and are quieter than it: each has a bubble of its
//! own, which is only there under the pointer.

use super::super::effect::Effect;
use super::switcher::{glyph, ink, reach, ring, size_of, squeezed};
use crate::geometry::{Rect, Size};
use crate::icons::Icon;
use crate::render::Result;
use crate::strings::{Lang, Text};
use crate::theme::bubble::Filled;
use crate::theme::pages::{BUBBLE_HEIGHT, CORNER_INSET, CORNER_LIGHT, TAB, TAB_STEP};
use crate::ui::{Id, Role, Ui, Value};

const CORNER: Id = Id::new("corner");
pub(super) const SETTINGS: Id = CORNER.child("settings");
pub(super) const PIN: Id = CORNER.child("pin");

/// Where the settings and the pin stand in `band`.
fn places(band: Rect) -> [Rect; 2] {
    let right = band.right() - CORNER_INSET - TAB;
    let top = band.center().y - TAB / 2.0;
    let pin = Rect::new(right, top, TAB, TAB);
    [pin.moved(-TAB_STEP, 0.0), pin]
}

/// Whether `id` is one of the two.
pub(super) fn has(id: Id) -> bool {
    id == SETTINGS || id == PIN
}

/// What the user asks for with the button `id`, when it is one of these.
pub(super) fn effect(id: Id, pinned: bool) -> Option<Effect> {
    match id {
        SETTINGS => Some(Effect::ShowSettings),
        PIN => Some(Effect::Pin(!pinned)),
        _ => None,
    }
}

/// Draws the two buttons in `band`. Whether the notch is `pinned` shows in
/// the pin: it is filled then, and white.
pub(super) fn draw(
    ui: &mut Ui<'_>,
    band: Rect,
    pinned: bool,
    fill: Option<Filled>,
    lang: Lang,
) -> Result<()> {
    let [settings, pin] = places(band).map(|place| ui.snap_rect(place));
    let name = Text::TraySettings.get(lang);
    ui.record(SETTINGS, Role::Button, reach(settings))
        .name(name)
        .detail(name);
    button(ui, SETTINGS, settings, (Icon::Settings, false), fill)?;
    // The name stays the same and the state says how it stands. The
    // tooltip says what a press does now.
    let does = if pinned {
        Text::NotchUnpin
    } else {
        Text::NotchPin
    };
    ui.record(PIN, Role::Button, reach(pin))
        .name(Text::NotchPin.get(lang))
        .detail(does.get(lang))
        .value(Value::Toggle(pinned));
    button(ui, PIN, pin, (Icon::Pin, pinned), fill)
}

fn button(
    ui: &mut Ui<'_>,
    id: Id,
    rect: Rect,
    (icon, on): (Icon, bool),
    fill: Option<Filled>,
) -> Result<()> {
    let levels = ui.levels(id, on);
    let active = levels.active();
    if active > 0.0 {
        let bubble = ui.snap_rect(rect.centered(Size::new(BUBBLE_HEIGHT, BUBBLE_HEIGHT)));
        let size = size_of(active) * squeezed(levels.press);
        ui.painter().scaled(bubble.center(), size, || {
            let light = if fill.is_some() { 1.0 } else { CORNER_LIGHT };
            ui.bubble(bubble, active * light, fill.map(|fill| fill.fill))
        })?;
    }
    let on = levels.on.clamp(0.0, 1.0);
    glyph(
        ui,
        icon,
        rect,
        ink(ui, active.max(on), active, fill),
        on,
        levels.hover,
    )?;
    ring(ui, rect, BUBBLE_HEIGHT, levels.focus);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::kit::ICON;
    use crate::theme::pages::{BAND, MARGIN};
    use crate::theme::shell::OPEN_WIDTH;

    #[test]
    fn the_last_icon_ends_above_the_edge_of_the_page() {
        let [settings, pin] = places(Rect::new(0.0, 0.0, OPEN_WIDTH, BAND));
        let icon = pin.centered(Size::new(ICON, ICON));
        assert_eq!(icon.right(), OPEN_WIDTH - MARGIN);
        assert_eq!(reach(settings).right(), reach(pin).left());
        assert_eq!(pin.center().y, BAND / 2.0);
    }

    #[test]
    fn the_pin_asks_for_the_other_way_round() {
        assert_eq!(effect(PIN, false), Some(Effect::Pin(true)));
        assert_eq!(effect(PIN, true), Some(Effect::Pin(false)));
        assert_eq!(effect(SETTINGS, true), Some(Effect::ShowSettings));
        assert_eq!(effect(CORNER, true), None);
    }
}
