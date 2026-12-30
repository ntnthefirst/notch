//! A row of a list, and the header above a group of rows.

use super::context::{Shown, pressable};
use super::icon::{self, Symbol};
use super::layout::Insets;
use super::{Id, Role, Ui};
use crate::geometry::{Rect, Size};
use crate::icons::Icon;
use crate::render::Result;
use crate::render::text::TextAlign;
use crate::theme::Color;
use crate::theme::kit::{ICON, RADIUS_SMALL, ROW_GAP, ROW_PAD};
use crate::theme::typography::{BODY, CAPTION};

/// The widest share of a row its value takes; the title gets the rest.
const VALUE_SHARE: f32 = 0.5;

/// A row and its state.
#[derive(Clone, Copy, Debug)]
pub struct Row<'t> {
    pub title: &'t str,
    /// A second line under the title. A row with one is drawn in a
    /// rectangle of [`ROW_TALL`](crate::theme::kit::ROW_TALL).
    pub subtitle: &'t str,
    /// Text at the far end: a time, a count, a state.
    pub value: &'t str,
    pub selected: bool,
    pub disabled: bool,
    /// An icon before the title. It shows its filled drawing while the
    /// row is selected.
    pub icon: Option<Icon>,
    /// An icon at the far end that says what choosing the row does: a
    /// chevron, an arrow out, a check.
    pub accessory: Option<Icon>,
    /// Width kept free before the title, for a picture.
    pub leading: f32,
    /// Width kept free at the far end, for a switch or a button.
    pub trailing: f32,
    /// Shown as its tooltip.
    pub detail: &'t str,
    /// Its place in the whole list, counted from zero, and how many rows
    /// the list has, also those that are not drawn. A screen reader says
    /// "3 of 12" with it.
    pub position: Option<(usize, usize)>,
}

impl<'t> Row<'t> {
    pub const fn new(title: &'t str) -> Self {
        Self {
            title,
            subtitle: "",
            value: "",
            selected: false,
            disabled: false,
            icon: None,
            accessory: None,
            leading: 0.0,
            trailing: 0.0,
            detail: "",
            position: None,
        }
    }

    pub const fn subtitle(self, subtitle: &'t str) -> Self {
        Self { subtitle, ..self }
    }

    pub const fn value(self, value: &'t str) -> Self {
        Self { value, ..self }
    }

    pub const fn selected(self, selected: bool) -> Self {
        Self { selected, ..self }
    }

    pub const fn disabled(self, disabled: bool) -> Self {
        Self { disabled, ..self }
    }

    pub const fn icon(self, icon: Icon) -> Self {
        Self {
            icon: Some(icon),
            ..self
        }
    }

    pub const fn accessory(self, icon: Icon) -> Self {
        Self {
            accessory: Some(icon),
            ..self
        }
    }

    pub const fn leading(self, width: f32) -> Self {
        Self {
            leading: width,
            ..self
        }
    }

    pub const fn trailing(self, width: f32) -> Self {
        Self {
            trailing: width,
            ..self
        }
    }

    pub const fn detail(self, detail: &'t str) -> Self {
        Self { detail, ..self }
    }

    pub const fn position(self, index: usize, count: usize) -> Self {
        Self {
            position: Some((index, count)),
            ..self
        }
    }

    /// The widths kept free at both ends: what the page asked for, and at
    /// least the room of an icon where the row shows one itself.
    fn free(&self) -> (f32, f32) {
        let with = |icon: Option<Icon>, width: f32| match icon {
            Some(_) => width.max(ICON),
            None => width,
        };
        (
            with(self.icon, self.leading),
            with(self.accessory, self.trailing),
        )
    }
}

/// The free places of a row that was drawn, for what the page puts there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowSlots {
    pub leading: Rect,
    pub trailing: Rect,
}

/// Where the parts of a row go.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Parts {
    slots: RowSlots,
    /// Title and subtitle.
    words: Rect,
}

fn parts(rect: Rect, leading: f32, trailing: f32) -> Parts {
    let inner = rect.inset(Insets::symmetric(ROW_PAD, 0.0));
    let (lead, rest) = if leading > 0.0 {
        inner.split_left(leading, ROW_GAP)
    } else {
        inner.split_left(0.0, 0.0)
    };
    let (words, trail) = if trailing > 0.0 {
        rest.split_right(trailing, ROW_GAP)
    } else {
        rest.split_right(0.0, 0.0)
    };
    Parts {
        slots: RowSlots {
            leading: lead,
            trailing: trail,
        },
        words,
    }
}

impl Ui<'_> {
    /// A row that can be chosen. Returns the places it kept free.
    pub fn row(&mut self, id: Id, rect: Rect, row: Row<'_>) -> Result<RowSlots> {
        let rect = self.snap_rect(rect);
        let recorded = self
            .frame
            .add(id, Role::ListItem, rect)
            .name(row.title)
            .also(&[row.subtitle, row.value])
            .detail(row.detail)
            .selected(row.selected)
            .disabled(row.disabled);
        if let Some((index, count)) = row.position {
            recorded.position(index, count);
        }
        let levels = self.look(
            id,
            Shown {
                disabled: row.disabled,
                on: row.selected,
                ..Shown::default()
            },
        );
        let palette = self.env.palette;
        let on = levels.on.clamp(0.0, 1.0);
        let clear = palette.fill_hover.alpha(0.0);
        let fill = pressable(clear, palette.fill_hover, palette.fill_pressed, &levels)
            .mix(palette.tint, on);
        self.surface(rect, RADIUS_SMALL, fill, clear);
        self.focus_ring(rect, RADIUS_SMALL, levels.focus, true);
        let (first, second) = if row.disabled {
            (palette.text_disabled, palette.text_disabled)
        } else {
            let active = levels.active();
            (
                palette.ink(palette.text, active).mix(palette.on_tint, on),
                palette
                    .ink(palette.text_secondary, active)
                    .mix(palette.on_tint_secondary, on),
            )
        };
        let (leading, trailing) = row.free();
        let parts = parts(rect, leading, trailing);
        let canvas = self.painter.canvas();
        let square = Size::new(ICON, ICON);
        if let Some(leads) = row.icon {
            let place = parts.slots.leading.centered(square);
            icon::paint(canvas, Symbol::Icon(leads), place, first, on)?;
        }
        if let Some(ends) = row.accessory {
            let place = parts.slots.trailing.centered(square);
            icon::paint(canvas, Symbol::Icon(ends), place, second, 0.0)?;
        }
        self.row_words(parts.words, &row, first, second)?;
        Ok(parts.slots)
    }

    /// The words of a row: its value at the far end, and its title with
    /// the second line under it.
    fn row_words(&mut self, room: Rect, row: &Row<'_>, first: Color, second: Color) -> Result<()> {
        let mut words = room;
        if !row.value.is_empty() {
            let most = (words.width() * VALUE_SHARE).floor();
            let width = self.width_of(row.value, BODY)?.ceil().min(most);
            let (rest, value) = words.split_right(width, ROW_GAP);
            self.words(value, row.value, BODY, second, 1, TextAlign::End)?;
            words = rest;
        }
        if row.subtitle.is_empty() {
            self.words(words, row.title, BODY, first, 1, TextAlign::Start)?;
        } else {
            let line = |style| self.text.scaled(style).line;
            let (upper, lower) = (line(BODY), line(CAPTION));
            let top = words.top() + (words.height() - upper - lower) / 2.0;
            let title = Rect::new(words.left(), top, words.width(), upper);
            let under = Rect::new(words.left(), top + upper, words.width(), lower);
            self.words(title, row.title, BODY, first, 1, TextAlign::Start)?;
            self.words(under, row.subtitle, CAPTION, second, 1, TextAlign::Start)?;
        }
        Ok(())
    }

    /// The name of the group of rows below it, over a hairline.
    pub fn section_header(&mut self, rect: Rect, title: &str) -> Result<()> {
        let rect = self.snap_rect(rect);
        let palette = self.env.palette;
        let line = self.hairline();
        self.frame
            .add(Id::of_words(title), Role::Header, rect)
            .name(title);
        let room = Rect::new(
            rect.left() + ROW_PAD,
            rect.top(),
            (rect.width() - 2.0 * ROW_PAD).max(0.0),
            rect.height() - line,
        );
        self.words(
            room,
            title,
            CAPTION.strong(),
            palette.text_tertiary,
            1,
            TextAlign::Start,
        )?;
        let rule = Rect::new(rect.left(), rect.bottom() - line, rect.width(), line);
        self.painter.fill_rect(rule, palette.hairline);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::kit::ROW;

    const RECT: Rect = Rect::new(0.0, 100.0, 300.0, ROW);

    #[test]
    fn a_plain_row_gives_all_its_room_to_the_words() {
        let parts = parts(RECT, 0.0, 0.0);
        assert_eq!(parts.words, Rect::new(8.0, 100.0, 284.0, ROW));
        assert_eq!(parts.slots.leading.width(), 0.0);
        assert_eq!(parts.slots.trailing.width(), 0.0);
    }

    #[test]
    fn free_places_stand_at_the_ends_with_a_gap_to_the_words() {
        let parts = parts(RECT, 16.0, 36.0);
        assert_eq!(parts.slots.leading, Rect::new(8.0, 100.0, 16.0, ROW));
        assert_eq!(parts.slots.trailing, Rect::new(256.0, 100.0, 36.0, ROW));
        assert_eq!(parts.words, Rect::new(32.0, 100.0, 216.0, ROW));
    }

    #[test]
    fn a_row_keeps_room_for_the_icons_it_shows_itself() {
        assert_eq!(Row::new("a").free(), (0.0, 0.0));
        let row = Row::new("a").icon(Icon::Calendar);
        assert_eq!(row.free(), (ICON, 0.0));
        let row = row.accessory(Icon::ChevronRight).trailing(36.0);
        assert_eq!(row.free(), (ICON, 36.0));
        // A picture that is wider than an icon keeps its own width.
        assert_eq!(row.leading(40.0).free(), (40.0, 36.0));
    }

    #[test]
    fn a_row_that_is_too_narrow_never_turns_inside_out() {
        let parts = parts(Rect::new(0.0, 0.0, 30.0, ROW), 16.0, 36.0);
        assert!(parts.words.width() >= 0.0);
        assert!(parts.slots.trailing.width() >= 0.0);
    }
}
