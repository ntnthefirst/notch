//! What the app does for calls: it follows who uses the microphone, mutes
//! it, goes back to the call, and runs the camera for the mirror.
//!
//! The run loop calls, all on the thread of the window:
//! - [`CallsApp::start`] once, with a `notify` that posts a message to
//!   that thread, and [`CallsApp::refresh`] when the message arrives and
//!   when the panel opens;
//! - [`CallsApp::read_microphone`] when the panel opens and when the sound
//!   reports a change of the microphone or of the devices;
//! - [`CallsApp::effect`] with every effect of the pages;
//! - [`CallsApp::follow`] after every frame, input and hiding, with what
//!   the host wants, and [`CallsApp::camera_frame`] when the `notify` given
//!   there posts its message, followed by a frame;
//! - [`CallsApp::call`] and [`CallsApp::state`] to lend the pages
//!   `Models::call` and `Models::calls`;
//! - [`CallsApp::settle_live`] right after every frame of the open panel,
//!   with where [`CALL_VIEW`](crate::pages::calls::CALL_VIEW) stands in it
//!   and a port of its own, made once with `ports.live_view.another()`
//!   before the media part takes that one; `None` when it is not there, while a page
//!   slides, while the notch grows or shrinks and while it is dragged. True
//!   means that the panel has to be drawn again;
//! - [`CallsApp::release_live`] before the panel hides.

#[cfg(test)]
#[cfg(feature = "dev")]
mod tests;

mod live;

use std::sync::Arc;

use crate::app::media::Seat;
use crate::calls::mirror::{Camera, CameraError, Feed};
use crate::calls::port::{Notify, Port, Unread};
use crate::calls::{Call, observe};
use crate::live_view::LiveView;
use crate::pages::calls::{CallTrouble, CallsEffect, CallsState};
use crate::pages::{Effect, Want, Wants};
use crate::platform::bitmap::Pixels;
use crate::platform::window::WindowId as PanelId;
use crate::sound::{Sound, SoundError};

/// The models of calls and what keeps them up to date.
#[derive(Default)]
pub struct CallsApp {
    call: Option<Call>,
    muted: Option<bool>,
    unread: Option<Unread>,
    /// What the last thing the user asked for ran into.
    refused: Option<CallTrouble>,
    feed: Option<Box<dyn Feed>>,
    picture: Option<Arc<Pixels>>,
    camera_trouble: Option<CameraError>,
    live: live::Live,
}

impl CallsApp {
    /// Starts following calls.
    pub fn start(&mut self, calls: &mut dyn Port, sound: &mut dyn Sound, notify: Notify) {
        self.unread = calls.watch(notify).err();
        self.refresh(calls);
        self.read_microphone(sound);
    }

    /// Looks again whether there is a call.
    pub fn refresh(&mut self, calls: &dyn Port) {
        match calls.usage() {
            Ok(usage) => {
                self.unread = None;
                let before = self.call.as_ref().map(|call| call.window);
                self.call = observe(self.call.as_ref(), &usage, &calls.windows());
                // What went wrong with one call says nothing about the next.
                if self.call.as_ref().map(|call| call.window) != before {
                    self.refused = None;
                }
            }
            Err(unread) => {
                self.unread = Some(unread);
                self.call = None;
            }
        }
    }

    pub fn read_microphone(&mut self, sound: &mut dyn Sound) {
        match sound.microphone_muted() {
            Ok(muted) => self.muted = muted,
            Err(error) => self.microphone_failed(error),
        }
    }

    fn microphone_failed(&mut self, error: SoundError) {
        self.muted = None;
        self.refused = Some(CallTrouble::Microphone(error));
    }

    /// Carries out an effect that is about calls. Returns whether it was.
    pub fn effect(&mut self, effect: &Effect, calls: &dyn Port, sound: &mut dyn Sound) -> bool {
        match effect {
            Effect::Calls(CallsEffect::MuteMicrophone(muted)) => {
                self.refused = None;
                match sound.set_microphone_muted(*muted) {
                    Ok(()) => self.read_microphone(sound),
                    Err(error) => self.refused = Some(CallTrouble::Microphone(error)),
                }
                true
            }
            Effect::ShowApp(window) => {
                let raised = calls.bring_to_front(*window);
                self.refused = raised.err().map(CallTrouble::Raise);
                if raised.is_err() {
                    self.refresh(calls);
                    // A window that is gone may have ended the call; the
                    // sentence about it still has to be read.
                    self.refused = raised.err().map(CallTrouble::Raise);
                }
                true
            }
            _ => false,
        }
    }

    /// Switches the camera on while `wants` asks for it, and off as soon
    /// as it does not.
    pub fn follow(
        &mut self,
        wants: Wants,
        camera: &mut dyn Camera,
        notify: crate::calls::mirror::Notify,
    ) {
        if !wants.has(Want::Camera) {
            self.release_camera();
            self.camera_trouble = None;
        } else if self.feed.is_none() && self.camera_trouble.is_none() {
            match camera.open(notify) {
                Ok(feed) => self.feed = Some(feed),
                Err(error) => self.camera_trouble = Some(error),
            }
        }
    }

    fn release_camera(&mut self) {
        self.feed = None;
        self.picture = None;
    }

    /// Takes the newest picture of the camera.
    pub fn camera_frame(&mut self) {
        match self.feed.as_mut().and_then(|feed| feed.latest()) {
            Some(Ok(picture)) => self.picture = Some(picture),
            Some(Err(error)) => {
                self.release_camera();
                self.camera_trouble = Some(error);
            }
            None => {}
        }
    }

    /// Lays the live picture of the call where the frame that was just
    /// drawn has room for it. Returns whether the panel has to be drawn
    /// again.
    pub fn settle_live(
        &mut self,
        seat: Option<Seat>,
        panel: PanelId,
        port: &mut dyn LiveView,
    ) -> bool {
        let window = self.call.as_ref().map(|call| call.window);
        self.live.settle(window, seat, panel, port)
    }

    pub fn release_live(&mut self, port: &mut dyn LiveView) {
        self.live.close(port);
    }

    pub const fn call(&self) -> Option<&Call> {
        self.call.as_ref()
    }

    pub fn state(&self) -> CallsState<'_> {
        CallsState {
            microphone: self.muted,
            mirror: self.picture.as_ref(),
            camera_trouble: self.camera_trouble,
            picture_trouble: self.live.failure(),
            trouble: self.refused.or(self.unread.map(CallTrouble::Unread)),
        }
    }
}
