//! Buttons with a label, with an icon, and chips.

use super::context::{Shown, pressable};
use super::icon::{self, Symbol};
use super::visuals::Levels;
use super::{Id, Role, Ui, Value};
use crate::geometry::{Rect, Size};
use crate::render::Result;
use crate::render::text::TextAlign;
use crate::theme::kit::{
    BUTTON_MIN_WIDTH, BUTTON_PAD, CHIP, CHIP_PAD, CONTROL, DISABLED_FILL, ICON, PRESS_SCALE,
};
use crate::theme::typography::{BODY, CAPTION};
use crate::theme::{Color, Palette, TextStyle};

/// How much a button asks to be noticed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Emphasis {
    /// One action among others.
    Plain,
    /// The one thing a zone is there for. At most one per zone.
    Primary,
    /// No surface until the pointer is on it: for an action beside text.
    Quiet,
    /// As quiet, without the accent: for an icon beside what matters more.
    Faint,
    /// Deletes or cannot be undone.
    Danger,
}

/// A button and its state.
#[derive(Clone, Copy, Debug)]
pub struct Button<'t> {
    /// What it shows, or for a button with an icon, what it is called.
    pub label: &'t str,
    pub emphasis: Emphasis,
    pub disabled: bool,
    /// For a button that stays in: whether it is in. `None` for a button
    /// that only does something.
    pub toggled: Option<bool>,
    /// For a button whose icon has two forms and whose name says what a
    /// click does: whether it shows the second one. It is no toggle, so
    /// its surface stays as it is.
    pub second_form: Option<bool>,
    turning: bool,
    /// Shown as its tooltip. A button with an icon shows its label there
    /// when this is empty.
    pub detail: &'t str,
    /// For a bare icon button that begins a row at the edge of its zone:
    /// its icon stands at that edge, and the ground that comes up reaches
    /// past it. Where it can be clicked stays as it is.
    pub leading: bool,
}

impl<'t> Button<'t> {
    pub const fn new(label: &'t str) -> Self {
        Self {
            label,
            emphasis: Emphasis::Plain,
            disabled: false,
            toggled: None,
            second_form: None,
            turning: false,
            detail: "",
            leading: false,
        }
    }

    pub const fn emphasis(self, emphasis: Emphasis) -> Self {
        Self { emphasis, ..self }
    }

    pub const fn primary(self) -> Self {
        self.emphasis(Emphasis::Primary)
    }

    pub const fn quiet(self) -> Self {
        self.emphasis(Emphasis::Quiet)
    }

    pub const fn faint(self) -> Self {
        self.emphasis(Emphasis::Faint)
    }

    pub const fn danger(self) -> Self {
        self.emphasis(Emphasis::Danger)
    }

    /// While `turning`, the icon goes round: something is going on.
    pub const fn turning(self, turning: bool) -> Self {
        Self { turning, ..self }
    }

    pub const fn disabled(self, disabled: bool) -> Self {
        Self { disabled, ..self }
    }

    pub const fn toggled(self, toggled: bool) -> Self {
        Self {
            toggled: Some(toggled),
            ..self
        }
    }

    /// Shows the second form of its icon, such as pause instead of play,
    /// without looking switched on.
    pub const fn second_form(self, second: bool) -> Self {
        Self {
            second_form: Some(second),
            ..self
        }
    }

    pub const fn leading(self) -> Self {
        Self {
            leading: true,
            ..self
        }
    }

    pub const fn detail(self, detail: &'t str) -> Self {
        Self { detail, ..self }
    }

    const fn is_on(&self) -> bool {
        matches!(self.toggled, Some(true))
    }
}

/// The colours of a button in one moment.
struct Coat {
    fill: Color,
    rim: Color,
    ink: Color,
}

impl Coat {
    /// The coat of an icon button that has no ground of its own at rest: a
    /// soft round one comes up under the pointer, when it is held and with
    /// the keyboard's focus. A contrast theme keeps its outline.
    fn bare(self, button: &Button<'_>, palette: &Palette, levels: &Levels) -> Self {
        let contrast = palette.ink_active.is_some();
        let clear = palette.fill_hover.alpha(0.0);
        let on = if button.second_form.is_some() {
            0.0
        } else {
            levels.on.clamp(0.0, 1.0)
        };
        let focus = levels.focus.clamp(0.0, 1.0);
        let shown = levels.active().max(focus).max(on);
        let rim = if contrast {
            palette.rim
        } else {
            self.rim.faded(shown)
        };
        if button.disabled {
            let rim = if contrast { self.rim } else { clear };
            return Self {
                fill: clear,
                rim,
                ..self
            };
        }
        let mut fill = pressable(clear, palette.fill_hover, palette.fill_pressed, levels);
        // In a contrast theme a filled button also changes its ink, which
        // only the pointer does. There the focus ring says enough.
        if !contrast {
            fill = fill.mix(palette.fill_hover, focus * (1.0 - levels.active()));
        }
        Self {
            fill: fill.mix(palette.tint, on),
            rim,
            ..self
        }
    }
}

impl Button<'_> {
    /// Whether an icon button keeps its ground at rest: the one thing its
    /// zone is there for, and play and pause.
    fn is_grounded(&self, symbol: Symbol) -> bool {
        self.emphasis == Emphasis::Primary || symbol == Symbol::PlayPause
    }

    fn coat(&self, palette: &Palette, levels: &Levels) -> Coat {
        let clear = palette.fill_hover.alpha(0.0);
        let on = match self.second_form {
            Some(_) => 0.0,
            None => levels.on.clamp(0.0, 1.0),
        };
        let (rest, hover, pressed, rim, ink) = match self.emphasis {
            Emphasis::Plain | Emphasis::Danger => (
                palette.fill,
                palette.fill_hover,
                palette.fill_pressed,
                palette.rim,
                if self.emphasis == Emphasis::Danger {
                    palette.negative
                } else {
                    palette.on_fill
                },
            ),
            Emphasis::Primary => (
                palette.accent_fill,
                palette.accent_fill_hover,
                palette.accent_fill_pressed,
                palette.rim,
                palette.on_accent,
            ),
            Emphasis::Quiet | Emphasis::Faint => (
                clear,
                palette.fill_hover,
                palette.fill_pressed,
                clear,
                if self.emphasis == Emphasis::Quiet {
                    palette.accent
                } else {
                    palette.text_secondary
                },
            ),
        };
        if self.disabled {
            let is_bare = matches!(self.emphasis, Emphasis::Quiet | Emphasis::Faint);
            let fill = if is_bare {
                clear
            } else {
                palette.fill.faded(DISABLED_FILL)
            };
            return Coat {
                fill,
                rim: rim.faded(DISABLED_FILL),
                ink: palette.text_disabled,
            };
        }
        // A button that is in wears the tint, whatever the pointer does.
        let fill = pressable(rest, hover, pressed, levels).mix(palette.tint, on);
        let ink = palette.ink(ink, levels.active()).mix(palette.on_tint, on);
        Coat { fill, rim, ink }
    }
}

impl Ui<'_> {
    /// A button with a label, as high as `rect` and with round ends.
    pub fn button(&mut self, id: Id, rect: Rect, button: Button<'_>) -> Result<()> {
        self.capsule(id, rect, button, BODY)
    }

    /// The width a button of the usual height takes to show `label` in
    /// full. In less it sets the label smaller, as long as large text
    /// leaves something to give, and only then cuts it off.
    pub fn button_width(&self, label: &str) -> Result<f32> {
        let style = self.label_style(label, BODY, Size::new(f32::INFINITY, CONTROL))?;
        let width = self.width_of(label, style)? + 2.0 * BUTTON_PAD;
        // One more: snapped to whole pixels the button may end up a little
        // narrower, and then the label would be cut off.
        Ok((width.ceil() + 1.0).max(BUTTON_MIN_WIDTH))
    }

    /// A chip: a small label that is picked or not.
    pub fn chip(
        &mut self,
        id: Id,
        rect: Rect,
        label: &str,
        picked: bool,
        disabled: bool,
    ) -> Result<()> {
        let chip = Button::new(label).toggled(picked).disabled(disabled);
        self.capsule(id, rect, chip, CAPTION)
    }

    /// A button as small as a chip, for a short label that is no choice.
    pub fn small_button(&mut self, id: Id, rect: Rect, button: Button<'_>) -> Result<()> {
        self.capsule(id, rect, button, CAPTION)
    }

    /// The width a chip takes to show `label` in full.
    pub fn chip_width(&self, label: &str) -> Result<f32> {
        let style = self.label_style(label, CAPTION, Size::new(f32::INFINITY, CHIP))?;
        Ok((self.width_of(label, style)? + 2.0 * CHIP_PAD).ceil())
    }

    /// A button around an icon, bare unless it is a primary one or play and
    /// pause, or around one of the icons that
    /// change shape while the button goes in: see [`Symbol`].
    pub fn icon_button(
        &mut self,
        id: Id,
        rect: Rect,
        button: Button<'_>,
        symbol: impl Into<Symbol>,
    ) -> Result<()> {
        // Without words on it, its name is what there is to explain.
        let detail = if button.detail.is_empty() {
            button.label
        } else {
            button.detail
        };
        let symbol = symbol.into();
        let (rect, mut coat, levels) = self.pressed_surface(id, rect, button.detail(detail));
        if !button.is_grounded(symbol) {
            coat = coat.bare(&button, self.env.palette, &levels);
        }
        let turns = button.turning.then(|| self.turns()).flatten();
        let rect = if button.leading {
            rect.moved(-self.snap(icon_inset(rect.width())), 0.0)
        } else {
            rect
        };
        let painter = self.painter;
        painter.scaled(rect.center(), press_scale(&levels), || {
            self.surface(rect, rect.height() / 2.0, coat.fill, coat.rim);
            let square = rect.centered(Size::new(ICON, ICON));
            painter.turned(square.center(), turns.unwrap_or(0.0), || {
                icon::paint(painter.canvas(), symbol, square, coat.ink, levels.on)
            })
        })
    }

    fn capsule(&mut self, id: Id, rect: Rect, button: Button<'_>, style: TextStyle) -> Result<()> {
        let (rect, coat, levels) = self.pressed_surface(id, rect, button);
        let pad = if style == CAPTION {
            CHIP_PAD
        } else {
            BUTTON_PAD
        };
        let painter = self.painter;
        painter.scaled(rect.center(), press_scale(&levels), || {
            self.surface(rect, rect.height() / 2.0, coat.fill, coat.rim);
            let room = Rect::new(
                rect.left() + pad,
                rect.top(),
                (rect.width() - 2.0 * pad).max(0.0),
                rect.height(),
            );
            let style = self.label_style(button.label, style, room.size)?;
            self.words(room, button.label, style, coat.ink, 1, TextAlign::Center)?;
            Ok(())
        })
    }

    /// Records a button, draws its focus ring, and works out what it
    /// looks like in this frame.
    fn pressed_surface(&mut self, id: Id, rect: Rect, button: Button<'_>) -> (Rect, Coat, Levels) {
        let rect = self.snap_rect(rect);
        let value = button.toggled.map_or(Value::None, Value::Toggle);
        self.frame
            .add(id, Role::Button, rect)
            .name(button.label)
            .detail(button.detail)
            .value(value)
            .selected(button.is_on())
            .disabled(button.disabled);
        let levels = self.look(
            id,
            Shown {
                disabled: button.disabled,
                on: button.is_on() || button.second_form == Some(true),
                ..Shown::default()
            },
        );
        self.focus_ring(rect, rect.height() / 2.0, levels.focus, false);
        (rect, button.coat(self.env.palette, &levels), levels)
    }
}

/// How far the icon of a bare button lies inside a button of this `width`.
/// A button that begins a row moves this far out, so its icon lines up with
/// the text above it.
pub fn icon_inset(width: f32) -> f32 {
    ((width - ICON) / 2.0).max(0.0)
}

/// How large a control is drawn while it is held down this far.
pub(super) fn press_scale(levels: &Levels) -> f32 {
    1.0 - (1.0 - PRESS_SCALE) * levels.press.clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::color::WHITE;
    use crate::theme::palette::DARK;

    const REST: Levels = Levels {
        hover: 0.0,
        press: 0.0,
        focus: 0.0,
        on: 0.0,
        value: 0.0,
    };
    const HOVER: Levels = Levels { hover: 1.0, ..REST };
    const PRESSED: Levels = Levels {
        press: 1.0,
        ..HOVER
    };

    #[test]
    fn a_plain_button_lightens_under_the_pointer_and_more_when_held() {
        let button = Button::new("Opslaan");
        assert_eq!(button.coat(&DARK, &REST).fill, DARK.fill);
        assert_eq!(button.coat(&DARK, &HOVER).fill, DARK.fill_hover);
        assert_eq!(button.coat(&DARK, &PRESSED).fill, DARK.fill_pressed);
        assert_eq!(button.coat(&DARK, &PRESSED).ink, DARK.on_fill);
    }

    #[test]
    fn each_emphasis_has_its_own_surface_and_ink() {
        let primary = Button::new("Klaar").primary().coat(&DARK, &REST);
        assert_eq!(
            (primary.fill, primary.ink),
            (DARK.accent_fill, DARK.on_accent)
        );
        let quiet = Button::new("Meer").quiet();
        assert_eq!(quiet.coat(&DARK, &REST).fill.a, 0.0);
        assert_eq!(quiet.coat(&DARK, &REST).ink, DARK.accent);
        assert_eq!(quiet.coat(&DARK, &HOVER).fill, DARK.fill_hover);
        let faint = Button::new("Terug").faint().coat(&DARK, &REST);
        assert_eq!((faint.fill.a, faint.ink), (0.0, DARK.text_secondary));
        let danger = Button::new("Wissen").danger().coat(&DARK, &HOVER);
        assert_eq!(danger.ink, DARK.negative);
    }

    #[test]
    fn a_disabled_button_is_faint_whatever_the_pointer_does() {
        for button in [Button::new("x"), Button::new("x").primary()] {
            let coat = button.disabled(true).coat(&DARK, &PRESSED);
            assert_eq!(coat.ink, DARK.text_disabled);
            assert_eq!(coat.fill, DARK.fill.faded(DISABLED_FILL));
        }
        let quiet = Button::new("x").quiet().disabled(true).coat(&DARK, &REST);
        assert_eq!(quiet.fill.a, 0.0);
    }

    #[test]
    fn a_button_that_is_in_wears_the_tint() {
        let on = Levels { on: 1.0, ..REST };
        let coat = Button::new("Vast").toggled(true).coat(&DARK, &on);
        assert_eq!((coat.fill, coat.ink), (DARK.tint, DARK.on_tint));
    }

    #[test]
    fn a_button_that_only_changes_its_icon_keeps_its_surface() {
        let on = Levels { on: 1.0, ..REST };
        for second in [false, true] {
            let button = Button::new("Pauzeren").second_form(second);
            assert_eq!(button.coat(&DARK, &on).fill, DARK.fill);
            assert!(!button.is_on());
        }
    }

    #[test]
    fn a_bare_icon_has_no_ground_until_it_is_used() {
        let button = Button::new("Volgende");
        let bare = |levels: &Levels| button.coat(&DARK, levels).bare(&button, &DARK, levels);
        let rest = bare(&REST);
        assert_eq!(
            (rest.fill.a, rest.rim.a, rest.ink),
            (0.0, 0.0, DARK.on_fill)
        );
        assert_eq!(bare(&HOVER).fill, DARK.fill_hover);
        assert_eq!(bare(&PRESSED).fill, DARK.fill_pressed);
        let focused = Levels { focus: 1.0, ..REST };
        assert_eq!(bare(&focused).fill, DARK.fill_hover);
        let on = Levels { on: 1.0, ..REST };
        let pinned = button.toggled(true);
        let coat = pinned.coat(&DARK, &on).bare(&pinned, &DARK, &on);
        assert_eq!(coat.fill, DARK.tint);
        let off = button.disabled(true);
        let coat = off.coat(&DARK, &HOVER).bare(&off, &DARK, &HOVER);
        assert_eq!((coat.fill.a, coat.ink), (0.0, DARK.text_disabled));
    }

    #[test]
    fn a_bare_icon_keeps_its_outline_in_a_contrast_theme() {
        let theme = Palette {
            ink_active: Some(Color::rgb(1, 2, 3)),
            rim: WHITE,
            ..DARK
        };
        for button in [Button::new("x"), Button::new("x").faint()] {
            let coat = button.coat(&theme, &REST).bare(&button, &theme, &REST);
            assert_eq!((coat.fill.a, coat.rim), (0.0, WHITE));
        }
    }

    #[test]
    fn the_icon_of_a_button_lies_half_the_room_left_over_inside_it() {
        assert_eq!(icon_inset(ICON + 12.0), 6.0);
        assert_eq!(icon_inset(0.0), 0.0);
    }

    #[test]
    fn only_primary_and_play_keep_their_ground() {
        let plain = Button::new("x");
        assert!(plain.is_grounded(Symbol::PlayPause));
        let add = Symbol::Icon(crate::icons::Icon::Add);
        assert!(plain.primary().is_grounded(add) && !plain.is_grounded(add));
    }

    #[test]
    fn in_a_contrast_theme_the_label_follows_the_surface() {
        let theme = Palette {
            ink_active: Some(Color::rgb(1, 2, 3)),
            fill_hover: WHITE,
            ..DARK
        };
        let coat = Button::new("x").danger().coat(&theme, &HOVER);
        assert_eq!((coat.fill, coat.ink), (WHITE, Color::rgb(1, 2, 3)));
    }

    #[test]
    fn a_held_button_is_drawn_a_little_smaller() {
        assert_eq!(press_scale(&REST), 1.0);
        assert_eq!(press_scale(&PRESSED), PRESS_SCALE);
    }
}
