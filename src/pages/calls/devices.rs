//! The right zone of the calls page: the microphone, the camera of the
//! call, and the button of the mirror.

use super::super::context::Context;
use super::super::layout::{Row, stack};
use super::super::text;
use super::CALLS;
use crate::geometry::{Rect, Size};
use crate::icons::{Icon, Style};
use crate::render::Result;
use crate::strings::Text;
use crate::theme::calls::{ABOUT_GAP, DEVICE_GAP};
use crate::theme::kit::{CONTROL, ICON_BUTTON, SPACE};
use crate::theme::typography::{BODY, CAPTION};
use crate::ui::{Button, Id, Label, Symbol, Tone, Ui};

pub(super) const MUTE: Id = CALLS.child("mute");
pub(super) const MIC_STATE: Id = CALLS.child("microphone-state");
const MIC_NAME: Id = CALLS.child("microphone-name");
pub(super) const CAMERA_STATE: Id = CALLS.child("camera-state");
const CAMERA_NAME: Id = CALLS.child("camera-name");
pub const MIRROR_BUTTON: Id = CALLS.child("mirror-button");

/// One device: its name, how it stands, and the place beside the words.
struct Device {
    name: (Id, Text),
    state: (Id, Text, Tone),
}

impl Device {
    fn height(ui: &Ui<'_>) -> f32 {
        let words = text::line(ui, text::frame(ui, CAPTION)) + text::line(ui, text::name(ui, BODY));
        words.max(ICON_BUTTON)
    }

    /// Draws the words and returns the square at the end of the row.
    fn draw(&self, ui: &mut Ui<'_>, rect: Rect, cx: &Context<'_>) -> Result<Rect> {
        let (words, end) = rect.split_right(ICON_BUTTON, ABOUT_GAP);
        let (label, body) = (text::frame(ui, CAPTION), text::name(ui, BODY));
        let (upper, lower) = words.split_top(text::line(ui, label), 0.0);
        let name = Label::new(self.name.1.get(cx.lang))
            .style(label)
            .tone(Tone::Secondary)
            .id(self.name.0);
        ui.label(upper, name)?;
        let (id, state, tone) = self.state;
        let lower = Rect::new(
            lower.left(),
            lower.top(),
            lower.width(),
            text::line(ui, body),
        );
        ui.label(
            lower,
            Label::new(state.get(cx.lang)).style(body).tone(tone).id(id),
        )?;
        Ok(end.centered(Size::new(ICON_BUTTON, ICON_BUTTON)))
    }
}

fn microphone(ui: &mut Ui<'_>, rect: Rect, cx: &Context<'_>) -> Result<()> {
    let muted = cx.models.calls.microphone;
    let (state, tone) = match muted {
        Some(true) => (Text::MicrophoneMuted, Tone::Warning),
        Some(false) => (Text::MicrophoneOn, Tone::Primary),
        None => (Text::MicrophoneNone, Tone::Tertiary),
    };
    let device = Device {
        name: (MIC_NAME, Text::Microphone),
        state: (MIC_STATE, state, tone),
    };
    let square = device.draw(ui, rect, cx)?;
    let does = if muted == Some(true) {
        Text::MicrophoneUnmute
    } else {
        Text::MicrophoneMute
    };
    let button = Button::new(does.get(cx.lang))
        .toggled(muted == Some(true))
        .disabled(muted.is_none());
    ui.icon_button(MUTE, square, button, Symbol::Struck(Icon::MicrophoneOff))
}

fn camera(ui: &mut Ui<'_>, rect: Rect, cx: &Context<'_>, on: bool) -> Result<()> {
    let (state, icon, tone) = if on {
        (Text::CameraOn, Icon::Camera, Tone::Positive)
    } else {
        (Text::CameraOff, Icon::CameraOff, Tone::Tertiary)
    };
    let device = Device {
        name: (CAMERA_NAME, Text::CameraName),
        state: (CAMERA_STATE, state, Tone::Primary),
    };
    let square = device.draw(ui, rect, cx)?;
    let side = crate::theme::kit::ICON;
    ui.icon(
        square.centered(Size::new(side, side)),
        icon,
        Style::Outline,
        tone,
    )
}

pub(super) fn draw(ui: &mut Ui<'_>, zone: Rect, cx: &Context<'_>, open: bool) -> Result<()> {
    let (top, bottom) = zone.split_bottom(CONTROL, SPACE);
    let height = Device::height(ui);
    // Without a call there is no camera of a call to speak of.
    let second = match cx.models.call {
        Some(_) => Row::new(height, DEVICE_GAP, 1),
        None => Row::NONE,
    };
    let [mic_row, camera_row] = stack(top, [Row::new(height, 0.0, 0), second]);
    if let Some(rect) = mic_row {
        microphone(ui, rect, cx)?;
    }
    if let (Some(rect), Some(call)) = (camera_row, cx.models.call) {
        camera(ui, rect, cx, call.camera_on)?;
    }
    let label = if open {
        Text::MirrorClose
    } else {
        Text::MirrorOpen
    }
    .get(cx.lang);
    let width = ui.button_width(label)?.min(zone.width());
    let rect = Rect::new(bottom.left(), bottom.top(), width, bottom.height());
    // In a call the way back to it is what the user most likely wants.
    let button = if cx.models.call.is_none() && !open {
        Button::new(label).primary()
    } else {
        Button::new(label)
    };
    ui.button(MIRROR_BUTTON, rect, button)
}
