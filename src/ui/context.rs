//! What an element is drawn with: the painter, the typesetter, the
//! conditions of this frame, and the frame it records itself in.

use super::field::Memory;
use super::image::Held;
use super::store::Store;
use super::visuals::{Levels, Visuals};
use super::{Adding, Frame, Id, Interaction, Pointing, Role, layout};
use crate::geometry::{Point, Rect, Size};
use crate::motion::Pace;
use crate::render::text::{Fit, Lines, TextAlign, Typesetter};
use crate::render::{Fade, Painter, Result};
use crate::theme::kit::{CARET_BLINK, FOCUS_GAP, FOCUS_WIDTH, RIM_PX};
use crate::theme::media::WAVE_DRAW_S;
use crate::theme::palette::DARK;
use crate::theme::{Color, Palette, TextStyle};

/// The conditions a frame is drawn under. Everything Windows lets the
/// user choose comes in here, so no element asks Windows anything.
#[derive(Clone, Copy, Debug)]
pub struct Env<'a> {
    /// Physical pixels per DIP.
    pub scale: f32,
    /// The time of this frame, in seconds on the clock all frames share.
    pub now: f64,
    /// Whether animations play, or Windows has them turned off.
    pub pace: Pace,
    /// The dark panel, or the colours of the contrast theme in use.
    pub palette: &'a Palette,
    /// How long the caret is on, and then off, in seconds. `None` when
    /// the user has turned blinking off.
    pub caret_blink: Option<f32>,
}

impl Env<'static> {
    /// The dark panel, with every setting of Windows as it comes.
    pub const fn dark(scale: f32, now: f64) -> Self {
        Self {
            scale,
            now,
            pace: Pace::Full,
            palette: &DARK,
            caret_blink: Some(CARET_BLINK),
        }
    }
}

/// What a frame still asks for after it was drawn. When it asks for
/// nothing, nothing has to run until the user does something.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Needs {
    /// Something is moving: the next frame is wanted as soon as the
    /// display takes one.
    pub animating: bool,
    /// Nothing may be moving, but at this time something changes by
    /// itself: the caret goes off, a tooltip is due.
    pub wake_at: Option<f64>,
}

impl Needs {
    /// Whether the picture stays as it is until the next event.
    pub fn is_idle(&self) -> bool {
        !self.animating && self.wake_at.is_none()
    }

    pub(super) fn wake(&mut self, at: f64) {
        let earliest = self.wake_at.map_or(at, |already| already.min(at));
        self.wake_at = Some(earliest);
    }
}

/// How an element stands, for [`Ui::look`] to turn into levels.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Shown {
    pub(super) disabled: bool,
    /// Switched on, or selected.
    pub(super) on: bool,
    pub(super) value: f32,
    /// The value is under the user's hand and must not lag behind it.
    pub(super) direct: bool,
    /// The focus shows however it was given, as it does for a text field.
    pub(super) focus_always: bool,
}

/// One frame being drawn. Every element is a method of this.
pub struct Ui<'a> {
    pub(super) painter: &'a Painter<'a>,
    pub(super) text: &'a Typesetter,
    pub(super) env: &'a Env<'a>,
    pub(super) frame: &'a mut Frame,
    pub(super) input: &'a Interaction,
    pub(super) visuals: &'a mut Visuals,
    pub(super) fields: &'a mut Store<Memory>,
    /// The pictures the render target has, each under the image it is
    /// drawn in.
    pub(super) pictures: &'a mut Store<Option<Held>>,
    /// Room for the rectangles of a selection, kept between frames.
    pub(super) rects: &'a mut Vec<Rect>,
    /// Where tooltips have to stay: the whole drawing area, or the part of
    /// it that the page says.
    pub(super) bounds: Rect,
    pub(super) needs: Needs,
}

impl<'a> Ui<'a> {
    /// The painter, for drawing that is not an element of the kit.
    pub fn painter(&self) -> &'a Painter<'a> {
        self.painter
    }

    pub fn typesetter(&self) -> &'a Typesetter {
        self.text
    }

    pub fn env(&self) -> &'a Env<'a> {
        self.env
    }

    pub fn palette(&self) -> &'a Palette {
        self.env.palette
    }

    /// Whether the pointer holds something down. A page keeps everything in
    /// its place until it is let go.
    pub fn is_holding(&self) -> bool {
        self.input.pressed().is_some()
    }

    /// How pointer and keyboard stand to the element `id`.
    pub fn pointing(&self, id: Id) -> Pointing {
        self.input.pointing(id)
    }

    /// `value` on the nearest whole pixel of this display.
    pub fn snap(&self, value: f32) -> f32 {
        layout::snap(value, self.env.scale)
    }

    /// `rect` with its sides on whole pixels of this display.
    pub fn snap_rect(&self, rect: Rect) -> Rect {
        layout::snap_rect(rect, self.env.scale)
    }

    /// The thickness of a line of one pixel, in DIPs.
    pub fn hairline(&self) -> f32 {
        layout::hairline(self.env.scale)
    }

    /// Keeps the tooltips of this frame inside `area`, for a page that does
    /// not cover everything that is drawn on.
    pub fn keep_tooltips_in(&mut self, area: Rect) {
        self.bounds = area;
    }

    /// Records an element that a page draws itself, so pointer, keyboard
    /// and screen reader know it like any other.
    pub fn record(&mut self, id: Id, role: Role, rect: Rect) -> Adding<'_> {
        self.frame.add(id, role, rect)
    }

    /// Records `id` as what holds the elements drawn by `inside`: a list
    /// and its rows, a group of controls.
    pub fn group<T>(
        &mut self,
        id: Id,
        role: Role,
        rect: Rect,
        name: &str,
        inside: impl FnOnce(&mut Self) -> Result<T>,
    ) -> Result<T> {
        self.frame.add(id, role, rect).name(name);
        self.frame.open(id);
        let drawn = inside(self);
        self.frame.close();
        drawn
    }

    /// Draws what `inside` draws through `rect` alone: cut off at its
    /// sides, or fading out towards the sides `fade` names. What lies
    /// outside takes no pointer either, as in a scroll area.
    pub fn clipped<T>(
        &mut self,
        rect: Rect,
        fade: Fade,
        inside: impl FnOnce(&mut Self) -> Result<T>,
    ) -> Result<T> {
        let rect = self.snap_rect(rect);
        self.frame.clip(rect);
        let painter = self.painter;
        let drawn = painter.fade(rect, fade, || inside(self));
        self.frame.unclip();
        drawn
    }

    /// Asks for the next frame: something drawn in this one is moving.
    pub fn animate(&mut self) {
        self.needs.animating = true;
    }

    /// Asks for a frame at `time`, when something drawn changes by itself.
    pub fn wake_at(&mut self, time: f64) {
        self.needs.wake(time);
    }

    /// How far an element that a page draws itself is into its states in
    /// this frame: under the pointer, held down, showing the focus ring,
    /// and `on` for switched on or selected. They travel as those of the
    /// kit's own controls do, and ask for the next frame while they move.
    pub fn levels(&mut self, id: Id, on: bool) -> Levels {
        self.look(
            id,
            Shown {
                on,
                ..Shown::default()
            },
        )
    }

    /// Moves the bars of a waveform on towards `bars` and writes where they
    /// are now into it. While any of them moves, the next frame is asked
    /// for at the pace of [`WAVE_DRAW_S`], which is all a small notch may
    /// cost.
    pub fn glide(&mut self, id: Id, bars: &mut [f32]) {
        let (now, pace) = (self.env.now, self.env.pace);
        if self.visuals.glide(id, bars, now, pace) {
            self.wake_at(now + WAVE_DRAW_S);
        }
    }

    /// How far `id` is into each of its states in this frame.
    pub(super) fn look(&mut self, id: Id, shown: Shown) -> Levels {
        let pointing = self.input.pointing(id);
        let focused = if shown.focus_always {
            pointing.focused
        } else {
            pointing.ring
        };
        let level = |yes: bool| if yes { 1.0 } else { 0.0 };
        let live = !shown.disabled;
        let aim = Levels {
            hover: level(live && pointing.hovered),
            press: level(live && pointing.pressed),
            focus: level(live && focused),
            on: level(shown.on),
            value: shown.value,
        };
        let (now, pace) = (self.env.now, self.env.pace);
        let (levels, moving) = self.visuals.levels(id, aim, shown.direct, now, pace);
        self.needs.animating |= moving;
        levels
    }

    /// Draws `text` in `rect` and returns the rectangle its lines cover.
    /// One line is centred between top and bottom; more lines start at
    /// the top. What does not fit ends in an ellipsis.
    pub(super) fn words(
        &mut self,
        rect: Rect,
        text: &str,
        style: TextStyle,
        color: Color,
        lines: u32,
        align: TextAlign,
    ) -> Result<Rect> {
        let fit = Fit {
            width: rect.width().max(0.0),
            lines: if lines <= 1 {
                Lines::One
            } else {
                Lines::AtMost(lines)
            },
            align,
        };
        let layout = self.text.layout(text, style, fit)?;
        let top = if lines <= 1 {
            rect.top() + (rect.height() - layout.size().height) / 2.0
        } else {
            rect.top()
        };
        // Text that starts between two pixels is soft at 100%.
        let origin = Point::new(self.snap(rect.left()), self.snap(top));
        self.painter.text(&layout, origin, color);
        Ok(layout.bounds().moved(origin.x, origin.y))
    }

    /// The style the label of a control is set in. It grows with the text
    /// size setting until its line fills the `room` the control has, and
    /// when it is still too wide it gives way before it is cut off. It
    /// never gets smaller than it is at 100%.
    pub(super) fn label_style(
        &self,
        label: &str,
        style: TextStyle,
        room: Size,
    ) -> Result<TextStyle> {
        let scale = self.text.text_scale();
        if scale <= 1.0 {
            return Ok(style);
        }
        let least = 1.0 / scale;
        let most = (room.height / (style.line * scale)).clamp(least, 1.0);
        let wide = self.width_of(label, style.resized(most))?;
        if wide <= room.width {
            return Ok(style.resized(most));
        }
        let factor = (most * room.width / wide).max(least);
        // A font may have a wider cut for smaller sizes: measure again.
        let wide = self.width_of(label, style.resized(factor))?;
        let slack = (room.width / wide.max(f32::MIN_POSITIVE)).min(1.0);
        Ok(style.resized((factor * slack).max(least)))
    }

    /// How wide `text` is on one line.
    pub(super) fn width_of(&self, text: &str, style: TextStyle) -> Result<f32> {
        Ok(self.text.layout(text, style, Fit::FREE)?.size().width)
    }

    /// Fills the surface of a control and draws the line around it, just
    /// inside its edge.
    pub(super) fn surface(&self, rect: Rect, radius: f32, fill: Color, rim: Color) {
        if fill.a > 0.0 {
            self.painter.fill_rounded(rect, radius, fill);
        }
        // Should the light fail, the plain rim still shows the control.
        if rim.a > 0.0 && self.env.palette.glass && self.shine(rect, radius, rim).is_ok() {
            return;
        }
        if rim.a > 0.0 {
            let width = layout::pixels(RIM_PX, self.env.scale);
            let inside = rect.grown(-width / 2.0);
            self.painter
                .stroke_rounded(inside, radius - width / 2.0, width, rim);
        }
    }

    /// Draws the ring that shows which control has the keyboard: around
    /// the control with some air, or just inside it where controls lie
    /// against each other. `level` is the focus of [`Ui::levels`].
    pub fn focus_ring(&self, rect: Rect, radius: f32, level: f32, inside: bool) {
        if level <= 0.0 {
            return;
        }
        let out = if inside {
            -FOCUS_WIDTH / 2.0
        } else {
            FOCUS_GAP + FOCUS_WIDTH / 2.0
        };
        let color = self.env.palette.focus.faded(level.min(1.0));
        self.painter
            .stroke_rounded(rect.grown(out), radius + out, FOCUS_WIDTH, color);
    }
}

/// The surface of a control that lightens under the pointer and more when
/// held down.
pub(super) fn pressable(rest: Color, hover: Color, pressed: Color, levels: &Levels) -> Color {
    rest.mix(hover, levels.hover).mix(pressed, levels.press)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_that_asks_for_nothing_is_idle() {
        let mut needs = Needs::default();
        assert!(needs.is_idle());
        needs.wake(4.0);
        needs.wake(2.5);
        needs.wake(3.0);
        assert_eq!(needs.wake_at, Some(2.5));
        assert!(!needs.is_idle());
        let moving = Needs {
            animating: true,
            wake_at: None,
        };
        assert!(!moving.is_idle());
    }

    #[test]
    fn a_control_goes_from_rest_through_hover_to_pressed() {
        let (rest, hover, pressed) = (
            Color::rgb(0, 0, 0),
            Color::rgb(100, 100, 100),
            Color::rgb(200, 200, 200),
        );
        let at = |hover_level: f32, press_level: f32| {
            let levels = Levels {
                hover: hover_level,
                press: press_level,
                ..Levels::default()
            };
            pressable(rest, hover, pressed, &levels)
        };
        assert_eq!(at(0.0, 0.0), rest);
        assert_eq!(at(1.0, 0.0), hover);
        assert_eq!(at(1.0, 1.0), pressed);
    }
}
