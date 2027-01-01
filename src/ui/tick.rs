//! The round box that ticks off a to-do.

use super::context::Shown;
use super::{Id, Role, Ui, Value};
use crate::geometry::{Rect, Size};
use crate::icons::{self, Icon, Style};
use crate::render::Result;
use crate::theme::Color;
use crate::theme::calendar_page::{TICK, TICK_FILL, TICK_LINE, TICK_MARK};

/// A tick box and its state.
#[derive(Clone, Copy, Debug)]
pub struct TickBox<'t> {
    /// What choosing it does.
    pub name: &'t str,
    pub done: bool,
    pub colour: Color,
    /// It only shows: what it belongs to cannot be changed here.
    pub fixed: bool,
}

impl Ui<'_> {
    /// A round box in the middle of `rect`, which is what can be hit.
    pub fn tick_box(&mut self, id: Id, rect: Rect, tick: TickBox<'_>) -> Result<()> {
        let rect = self.snap_rect(rect);
        self.frame
            .add(id, Role::Button, rect)
            .name(tick.name)
            .value(Value::Toggle(tick.done))
            .disabled(tick.fixed);
        let levels = self.look(
            id,
            Shown {
                disabled: tick.fixed,
                on: tick.done,
                ..Shown::default()
            },
        );
        let center = rect.center();
        self.focus_ring(
            rect.centered(Size::new(TICK, TICK)),
            TICK / 2.0,
            levels.focus,
            false,
        );
        let radius = (TICK - TICK_LINE) / 2.0;
        let painter = self.painter;
        if tick.done {
            painter.fill_circle(center, TICK / 2.0, tick.colour.faded(TICK_FILL));
            let mark = rect.centered(Size::new(TICK_MARK, TICK_MARK));
            let ink = self.env.palette.text;
            return icons::paint(painter.canvas(), Icon::Check, mark, ink, Style::Outline);
        }
        let hover = levels.active();
        if hover > 0.0 {
            let fill = self.env.palette.fill_hover.faded(hover);
            painter.fill_circle(center, TICK / 2.0, fill);
        }
        painter.stroke_circle(center, radius, TICK_LINE, tick.colour);
        Ok(())
    }
}
