//! The controls of a row, and what stands under its words.

use super::super::block::{Below, Control, Press, Widget};
use super::super::fields::{Fields, LINK, MAIL_PASSWORD, PASSWORD};
use super::zones;
use crate::geometry::{Rect, Size};
use crate::icons::{Icon, Style};
use crate::pages::text;
use crate::render::Result;
use crate::settings::appearance::Bubble;
use crate::theme::Color;
use crate::theme::bubble::dot;
use crate::theme::calendar::{COLOURS, colour_on};
use crate::theme::kit::{
    CONTROL, ICON, ICON_BUTTON, RADIUS_SMALL, SEGMENT_PAD, SPACE, SPACE_TIGHT, SWITCH_WIDTH,
};
use crate::theme::settings_window::{
    CONTROL_GAP, SEGMENT_MIN, SHAPE_CONTRAST, SWATCH, SWATCH_DOT, SWATCH_RING,
};
use crate::theme::typography::BODY;
use crate::ui::{Button, Field, Id, Label, Role, Tone, Ui, Value};

fn widget_width(ui: &Ui<'_>, widget: &Widget) -> Result<f32> {
    Ok(match widget {
        Widget::Switch { .. } => SWITCH_WIDTH,
        Widget::Press(press) if press.icon.is_some() => ICON_BUTTON,
        Widget::Press(press) => ui.button_width(&press.label)?,
    })
}

/// The width `control` asks for, at most `room`.
pub(super) fn width(ui: &Ui<'_>, control: &Control, room: f32) -> Result<f32> {
    let wanted = match control {
        Control::None => 0.0,
        Control::Value(words) => text::width(ui, words, BODY)?.min(room / 2.0),
        Control::Widgets(widgets) => {
            let mut wide = 0.0;
            for widget in widgets {
                wide += widget_width(ui, widget)? + CONTROL_GAP;
            }
            (wide - CONTROL_GAP).max(0.0)
        }
        Control::Choice { labels, .. } => {
            let mut widest = SEGMENT_MIN;
            for label in labels {
                widest = widest.max(ui.button_width(label)? - 2.0 * SPACE + SEGMENT_PAD);
            }
            widest * labels.len() as f32
        }
    };
    Ok(wanted.min(room).ceil())
}

/// The height `control` takes in `width`: buttons that do not fit beside
/// each other go on to the next line.
pub(super) fn height(ui: &Ui<'_>, control: &Control, width: f32) -> Result<f32> {
    Ok(match control {
        Control::None => 0.0,
        Control::Value(_) => text::line(ui, BODY),
        Control::Choice { .. } => CONTROL,
        Control::Widgets(widgets) => {
            let places = places(ui, widgets, Rect::new(0.0, 0.0, width, CONTROL))?;
            places.last().map_or(0.0, |place| place.bottom())
        }
    })
}

/// Where each widget goes: from the left, as many to a line as fit.
fn places(ui: &Ui<'_>, widgets: &[Widget], area: Rect) -> Result<Vec<Rect>> {
    let mut places = Vec::with_capacity(widgets.len());
    let (mut left, mut top) = (area.left(), area.top());
    for widget in widgets {
        let wide = widget_width(ui, widget)?.min(area.width());
        if left > area.left() && left + wide > area.right() + 0.5 {
            left = area.left();
            top += CONTROL + SPACE_TIGHT;
        }
        places.push(Rect::new(left, top, wide, CONTROL));
        left += wide + CONTROL_GAP;
    }
    Ok(places)
}

pub(super) fn draw(ui: &mut Ui<'_>, control: &Control, rect: Rect, title: &str) -> Result<()> {
    match control {
        Control::None => Ok(()),
        Control::Value(words) => {
            let label = Label::new(words).tone(Tone::Secondary).trailing();
            ui.label(rect, label).map(drop)
        }
        Control::Choice { id, labels, chosen } => {
            let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
            ui.segmented(*id, rect, title, &labels, *chosen, false)
        }
        Control::Widgets(widgets) => {
            let places = places(ui, widgets, rect)?;
            for (widget, place) in widgets.iter().zip(places) {
                match widget {
                    Widget::Switch {
                        id,
                        name,
                        on,
                        disabled,
                    } => ui.switch(*id, place, name, *on, *disabled)?,
                    Widget::Press(press) => button(ui, press, place, title)?,
                }
            }
            Ok(())
        }
    }
}

fn button(ui: &mut Ui<'_>, press: &Press, rect: Rect, title: &str) -> Result<()> {
    let mut button = Button::new(&press.label)
        .emphasis(press.emphasis)
        .disabled(press.disabled);
    if let Some(toggled) = press.toggled {
        button = button.toggled(toggled);
    }
    match press.icon {
        Some(icon) => ui.icon_button(press.id, rect, button, icon),
        None => ui.button(press.id, rect, button.detail(title)),
    }
}

pub(super) fn below(ui: &mut Ui<'_>, below: &Below, rect: Rect, fields: &Fields) -> Result<()> {
    match below {
        Below::Field {
            id,
            name,
            placeholder,
        } => match fields.get(*id) {
            Some(editor) => {
                let field = Field::new(name, editor).placeholder(placeholder);
                // A link to a calendar is a key to what is in it.
                let field = match *id {
                    LINK => field.secret(),
                    PASSWORD | MAIL_PASSWORD => field.masked(),
                    _ => field,
                };
                ui.text_field(*id, rect, &field)
            }
            None => Ok(()),
        },
        Below::Swatches { id, chosen, name } => swatches(ui, *id, rect, *chosen, name),
        Below::Bubbles { id, chosen, names } => {
            bubbles(ui, *id, rect, *chosen, names);
            Ok(())
        }
        Below::Progress { id, name, part } => ui.progress_bar(*id, rect, name, Some(*part)),
        Below::Zones { id, places, names } => zones::draw(ui, *id, rect, places, names),
    }
}

/// The colours a calendar can have.
fn swatches(ui: &mut Ui<'_>, id: Id, rect: Rect, chosen: u8, what: &str) -> Result<()> {
    let palette = ui.palette();
    let dots: Vec<_> = (0..COLOURS.len())
        .map(|index| {
            let color = colour_on(palette, index as u8);
            (format!("{what} {}", index + 1), color)
        })
        .collect();
    dots_in(ui, id, rect, usize::from(chosen), &dots);
    Ok(())
}

/// What the bubble in the panel can be filled with. The names show as
/// tooltips: glass cannot be told by its dot.
fn bubbles(ui: &mut Ui<'_>, id: Id, rect: Rect, chosen: usize, names: &[String]) {
    let light = ui.palette().is_light();
    let dots: Vec<_> = names
        .iter()
        .zip(Bubble::ALL)
        .map(|(name, bubble)| (name.clone(), dot(*bubble, light)))
        .collect();
    dots_in(ui, id, rect, chosen, &dots);
}

/// A row of colours, the chosen one with a ring. A thin line keeps a dot
/// apart from a card of its own colour.
fn dots_in(ui: &mut Ui<'_>, id: Id, rect: Rect, chosen: usize, dots: &[(String, Color)]) {
    let count = dots.len() as f32;
    let step = SWATCH.min((rect.width() - (count - 1.0) * SPACE_TIGHT) / count);
    for (index, (name, color)) in dots.iter().enumerate() {
        let left = rect.left() + index as f32 * (step + SPACE_TIGHT);
        let place = ui.snap_rect(Rect::new(left, rect.top(), step, step));
        let item = id.item(index as u64);
        let picked = chosen == index;
        ui.record(item, Role::Button, place)
            .name(name)
            .detail(name)
            .value(Value::Toggle(picked))
            .selected(picked);
        let levels = ui.levels(item, picked);
        let dot = place.centered(Size::new(SWATCH_DOT, SWATCH_DOT));
        let palette = ui.palette();
        ui.painter().fill_rounded(dot, SWATCH_DOT / 2.0, *color);
        if color.contrast_on(palette.surface.over(palette.shell)) < SHAPE_CONTRAST {
            let line = ui.hairline();
            let inside = dot.grown(-line / 2.0);
            ui.painter()
                .stroke_rounded(inside, inside.height() / 2.0, line, palette.text_tertiary);
        }
        if picked {
            let ring = dot.grown(2.0 * SWATCH_RING);
            ui.painter()
                .stroke_rounded(ring, ring.height() / 2.0, SWATCH_RING, palette.text);
        }
        ui.focus_ring(place, place.height() / 2.0, levels.focus, true);
    }
}

/// The handle a row is dragged by.
pub(super) fn handle(ui: &mut Ui<'_>, id: Id, rect: Rect, name: &str) -> Result<()> {
    ui.record(id, Role::Viewport, rect).name(name);
    let levels = ui.levels(id, false);
    let palette = ui.palette();
    let lit = levels.hover.max(levels.press);
    if lit > 0.0 {
        ui.painter()
            .fill_rounded(rect, RADIUS_SMALL, palette.fill_hover.faded(lit));
    }
    ui.focus_ring(rect, RADIUS_SMALL, levels.focus, true);
    let square = rect.centered(Size::new(ICON, ICON));
    ui.icon(square, Icon::DragHandle, Style::Outline, Tone::Secondary)
}
