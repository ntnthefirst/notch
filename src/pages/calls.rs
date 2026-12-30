//! The calls page: the call that is going on on the left, a picture in the
//! middle, and on the right the microphone, the camera and the mirror.
//!
//! The picture is the window of the call, or the camera while the mirror
//! is open. The page draws only the quiet place of that window and names
//! it [`CALL_VIEW`]: the small live video is laid over it by the app.

mod about;
mod devices;
mod state;

#[cfg(test)]
#[cfg(feature = "dev")]
mod tests;

pub use devices::MIRROR_BUTTON;
pub use state::{CallTrouble, CallsEffect, CallsState};

use super::context::Context;
use super::effect::{Effect, Reply};
use super::input::Loose;
use super::layout::{hairline_between, three_zones};
use super::page::{Page, PageId, Want, Wants};
use super::shared::Place;
use crate::geometry::Rect;
use crate::icons::Icon;
use crate::render::Result;
use crate::strings::Text;
use crate::theme::calls::{ABOUT_WIDTH, DEVICES_WIDTH, PICTURE_RADIUS};
use crate::ui::Rolling;
use crate::ui::{Action, Id, Image, Key, Picture, Status, Tone, Ui};

/// Every element of the page is named under this.
const CALLS: Id = Id::new("calls");
/// The place of the window of the call. Present in a frame only while the
/// live video belongs there.
pub const CALL_VIEW: Id = CALLS.child("view");
const IDLE: Id = CALLS.child("no-picture");
pub(super) const MIRROR: Id = CALLS.child("mirror");

/// The calls page. It keeps whether the mirror is open and the duration
/// that rolls.
#[derive(Debug, Default)]
pub struct Calls {
    mirror: bool,
    duration: Option<Rolling>,
}

impl Calls {
    /// The middle zone: the camera, or the place of the window of the call.
    fn picture(&self, ui: &mut Ui<'_>, rect: Rect, cx: &Context<'_>) -> Result<()> {
        let state = cx.models.calls;
        if self.mirror {
            if let Some(trouble) = state.camera_trouble {
                let sentence = trouble.sentence(cx.lang);
                let status = Status::failed(&sentence, "").icon(Icon::CameraOff, Tone::Warning);
                return ui.status(MIRROR, rect, status);
            }
            let picture = state.mirror.map_or(Picture::Loading, Picture::Ready);
            let image = Image::new(Text::MirrorPicture.get(cx.lang), picture);
            return ui.image(MIRROR, rect, image.radius(PICTURE_RADIUS));
        }
        if let (Some(_), Some(why)) = (cx.models.call, state.picture_trouble) {
            let sentence = why.sentence(cx.lang);
            let status = Status::failed(&sentence, "").icon(Icon::Video, Tone::Tertiary);
            return ui.status(CALL_VIEW, rect, status);
        }
        let (id, name, icon) = match cx.models.call {
            Some(_) => (CALL_VIEW, Text::CallWindow, Icon::Video),
            None => (IDLE, Text::MirrorOpen, Icon::Mirror),
        };
        let image = Image::new(name.get(cx.lang), Picture::Missing)
            .radius(PICTURE_RADIUS)
            .fallback(icon);
        ui.image(id, rect, image)
    }
}

impl Page for Calls {
    fn id(&self) -> PageId {
        PageId::Calls
    }

    fn draw(&mut self, ui: &mut Ui<'_>, place: &mut Place<'_>, cx: &Context<'_>) -> Result<()> {
        let [left, middle, right] = three_zones(place.area(), ABOUT_WIDTH, DEVICES_WIDTH);
        hairline_between(ui, left, middle);
        hairline_between(ui, middle, right);
        about::draw(ui, left, cx, &mut self.duration)?;
        self.picture(ui, middle, cx)?;
        devices::draw(ui, right, cx, self.mirror)
    }

    fn act(&mut self, action: Action, cx: &Context<'_>, reply: &mut Reply<'_>) {
        let Action::Activate(id) = action else {
            return;
        };
        if id == devices::MIRROR_BUTTON {
            self.mirror = !self.mirror;
        } else if id == about::RETURN {
            if let Some(call) = cx.models.call {
                reply.ask(Effect::ShowApp(call.window));
            }
        } else if id == devices::MUTE {
            if let Some(muted) = cx.models.calls.microphone {
                reply.ask(Effect::Calls(CallsEffect::MuteMicrophone(!muted)));
            }
        }
    }

    /// Escape closes the mirror before it closes the panel.
    fn loose(&mut self, input: Loose, _cx: &Context<'_>, _reply: &mut Reply<'_>) -> bool {
        let closes = matches!(input, Loose::Key(stroke) if stroke.key == Key::Escape);
        let used = closes && self.mirror;
        if used {
            self.mirror = false;
        }
        used
    }

    /// The camera is never left on behind the user's back.
    fn hidden(&mut self) {
        self.mirror = false;
        self.duration = None;
    }

    fn wants(&self, _cx: &Context<'_>) -> Wants {
        if self.mirror {
            Wants::NONE.with(Want::Camera)
        } else {
            Wants::NONE
        }
    }
}
