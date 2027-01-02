//! The two buttons at the right end of the band: the settings, and the
//! pin that keeps the small notch on screen. They speak the language of
//! the page switcher and are quieter than it: each has a bubble of its
//! own, which is only there under the pointer.

use super::super::effect::Effect;
use super::switcher::{glyph, ink, reach, ring, size_of, squeezed};
use crate::geometry::{Point, Rect, Size};
use crate::icons::Icon;
use crate::render::Result;
use crate::strings::{Lang, Text};
use crate::theme::bubble::Filled;
use crate::theme::kit::ICON;
use crate::theme::pages::{
    BUBBLE_HEIGHT, CORNER_INSET, CORNER_LIGHT, MARK, MARK_RING, TAB, TAB_STEP,
};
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

/// What the two buttons show.
#[derive(Clone, Copy)]
pub(super) struct State {
    /// The small notch stays on screen.
    pub(super) pinned: bool,
    /// There is a newer version of Notch, which the settings tell about.
    pub(super) newer: bool,
}

/// Draws the two buttons in `band`. Whether the notch is pinned shows in
/// the pin: it is filled then, and white. A dot on the gear says that
/// there is a newer version.
pub(super) fn draw(
    ui: &mut Ui<'_>,
    band: Rect,
    State { pinned, newer }: State,
    fill: Option<Filled>,
    lang: Lang,
) -> Result<()> {
    let [settings, pin] = places(band).map(|place| ui.snap_rect(place));
    let name = if newer {
        Text::UpdateMarkGear
    } else {
        Text::TraySettings
    };
    let name = name.get(lang);
    ui.record(SETTINGS, Role::Button, reach(settings))
        .name(name)
        .detail(name);
    button(ui, SETTINGS, settings, (Icon::Settings, false), fill)?;
    if newer {
        dot(ui, settings);
    }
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

/// A dot at the corner of the icon in the middle of `rect`, in a ring of
/// the panel, so that it stands apart from the icon.
fn dot(ui: &mut Ui<'_>, rect: Rect) {
    let icon = rect.centered(Size::new(ICON, ICON));
    let middle = Point::new(icon.right() - MARK / 2.0, icon.top() + MARK / 2.0);
    let dot = Rect::new(middle.x - MARK / 2.0, middle.y - MARK / 2.0, MARK, MARK);
    let ring = dot.grown(MARK_RING);
    let palette = ui.palette();
    ui.painter()
        .fill_rounded(ring, ring.height() / 2.0, palette.shell);
    ui.painter()
        .fill_rounded(dot, dot.height() / 2.0, palette.accent);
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
