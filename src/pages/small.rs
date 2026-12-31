//! The small notch: what it shows, chosen by the ranking, and what its
//! gestures ask for. One thing at each end, on true black.

mod draw;
mod notice;
mod reminder;
#[cfg(test)]
#[cfg(feature = "dev")]
mod tests;

use super::context::{Context, Sound};
use super::effect::Effect;
use super::input::{Input, Wheel};
use super::page::{Want, Wants};
use super::smart::Showing;
use crate::geometry::Point;
use crate::media::gestures::{Action as Gesture, Button, Gestures, nudged_volume};
use crate::media::{Command, Media};
use crate::theme::pages::SWIPE_SLOP;
use crate::theme::small::{ECHO_SECONDS, VOLUME_TRUST_MS};
use crate::ui::{Action, Event, Id, Kit};

pub(super) use draw::draw;
pub(super) use notice::look;
use reminder::SEEN;

/// The whole small notch, as the one button it is: it opens the panel.
pub const NOTCH: Id = Id::new("small-notch");

/// A press on the notch, which is a click until it moves.
#[derive(Clone, Copy, Debug)]
struct Press {
    at: Point,
    moved: bool,
}

/// The volume the notch shows for a moment after the user changed it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Echo {
    pub(super) sound: Sound,
    /// On the clock of the frames, in seconds.
    pub(super) until: f64,
}

/// What the small notch keeps between events.
#[derive(Debug, Default)]
pub struct Small {
    gestures: Gestures,
    press: Option<Press>,
    /// The volume last asked for, and when, on the millisecond clock.
    asked: Option<(f32, u64)>,
    echo: Option<Echo>,
}

impl Small {
    /// The volume to show instead of the usual content, while the user
    /// is changing it.
    pub(super) fn echo(&mut self, now: f64) -> Option<Echo> {
        self.echo = self.echo.filter(|echo| echo.until > now);
        self.echo
    }

    /// Forgets a gesture that was going on, as when the notch goes away.
    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }

    /// What the app has to keep going for what the notch shows.
    pub(super) fn wants(showing: &Showing<'_>) -> Wants {
        // The calendar decides what shows, so it is always wanted.
        let wants = Wants::NONE.with(Want::Agenda);
        match showing {
            Showing::Music(_) => wants.with(Want::Artwork).with(Want::Waveform),
            _ => wants,
        }
    }

    /// Takes in what the user did on the small notch.
    pub(super) fn input(
        &mut self,
        kit: &mut Kit,
        input: Input,
        cx: &Context<'_>,
        effects: &mut Vec<Effect>,
    ) {
        let now = cx.env.now;
        match input {
            Input::Down { at, .. } => {
                kit.handle(Event::Down(at), now);
                if kit.interaction().pressed() == Some(NOTCH) {
                    self.gestures.drag_started();
                    self.press = Some(Press { at, moved: false });
                }
            }
            Input::Move(at) => {
                kit.handle(Event::Move(at), now);
                self.dragged(at, cx, effects);
            }
            Input::Up(at) => {
                let action = kit.handle(Event::Up(at), now);
                let dragged = self.press.take().is_some_and(|press| press.moved);
                self.gestures.drag_ended();
                if !dragged {
                    activated(action, cx, effects);
                }
            }
            Input::Leave | Input::Cancel => {
                if input == Input::Cancel {
                    kit.handle(Event::Blur, now);
                }
                kit.handle(Event::Leave, now);
                self.press = None;
                self.gestures.drag_ended();
            }
            Input::MiddleClick(_) => {
                let gesture = self.gestures.clicked(Button::Middle);
                self.carry_out(gesture, cx, effects);
            }
            Input::Wheel(wheel) => self.scrolled(wheel, cx, effects),
            Input::Key(stroke) => {
                activated(kit.handle(Event::KeyDown(stroke.key), now), cx, effects);
            }
            Input::KeyUp(key) => {
                activated(kit.handle(Event::KeyUp(key), now), cx, effects);
            }
            Input::Blur => {
                kit.handle(Event::Blur, now);
            }
            // There is nothing to type into.
            Input::Text(_) => {}
        }
    }

    /// Sideways is a swipe to another track, up and down is the volume.
    fn scrolled(&mut self, wheel: Wheel, cx: &Context<'_>, effects: &mut Vec<Effect>) {
        let now_ms = cx.now_ms();
        let gesture = if wheel.is_sideways() {
            self.gestures.scrolled_sideways(wheel.dx, now_ms)
        } else {
            self.gestures.scrolled(wheel.dy, now_ms)
        };
        self.carry_out(gesture, cx, effects);
    }

    fn dragged(&mut self, at: Point, cx: &Context<'_>, effects: &mut Vec<Effect>) {
        let Some(press) = self.press.as_mut() else {
            return;
        };
        let (dx, dy) = (at.x - press.at.x, at.y - press.at.y);
        // A press that travelled is no click, wherever it ends.
        press.moved |= dx.abs().max(dy.abs()) >= SWIPE_SLOP;
        let gesture = self.gestures.dragged(dx, dy);
        self.carry_out(gesture, cx, effects);
    }

    fn carry_out(&mut self, gesture: Option<Gesture>, cx: &Context<'_>, effects: &mut Vec<Effect>) {
        match gesture {
            Some(Gesture::NextTrack) => change_track(Command::Next, cx, effects),
            Some(Gesture::PreviousTrack) => change_track(Command::Previous, cx, effects),
            Some(Gesture::Volume(change)) => self.change_volume(change, cx, effects),
            Some(Gesture::ToggleMute) => self.toggle_mute(cx, effects),
            None => {}
        }
    }

    fn change_volume(&mut self, change: f32, cx: &Context<'_>, effects: &mut Vec<Effect>) {
        // Without a device that plays there is no volume to change.
        let Some(sound) = cx.models.sound else {
            return;
        };
        let now_ms = cx.now_ms();
        // The device reports a new volume a moment after it was asked
        // for; until then a fast wheel goes on from what was asked.
        let from = match self.asked {
            Some((volume, at)) if now_ms.saturating_sub(at) <= VOLUME_TRUST_MS => volume,
            _ => sound.volume,
        };
        let volume = nudged_volume(from, change);
        // Turning the volume up is asking for sound.
        let muted = sound.muted && change <= 0.0;
        if muted != sound.muted {
            effects.push(Effect::SetMuted(muted));
        }
        if volume != from {
            effects.push(Effect::SetVolume(volume));
        }
        self.asked = Some((volume, now_ms));
        self.show(Sound { volume, muted }, cx);
    }

    fn toggle_mute(&mut self, cx: &Context<'_>, effects: &mut Vec<Effect>) {
        let Some(sound) = cx.models.sound else {
            return;
        };
        let muted = !sound.muted;
        effects.push(Effect::SetMuted(muted));
        self.show(Sound { muted, ..sound }, cx);
    }

    fn show(&mut self, sound: Sound, cx: &Context<'_>) {
        self.echo = Some(Echo {
            sound,
            until: cx.env.now + ECHO_SECONDS,
        });
    }
}

/// The user used the notch, or a button of the reminder or the notice on
/// it. Opening the panel on a reminder is having seen it.
fn activated(action: Action, cx: &Context<'_>, effects: &mut Vec<Effect>) {
    let Action::Activate(id) = action else {
        return;
    };
    let reminds = cx.models.reminder.is_some();
    if id == NOTCH {
        effects.extend(reminder::pressed(SEEN, cx));
        effects.extend(notice::opened(cx).filter(|_| !reminds));
        effects.push(Effect::Open);
    } else if reminds {
        effects.extend(reminder::pressed(id, cx));
    } else {
        effects.extend(notice::pressed(id, cx));
    }
}

/// Asks the session that plays for the next or the previous track, when
/// it has one to go to.
fn change_track(command: Command, cx: &Context<'_>, effects: &mut Vec<Effect>) {
    let Some(session) = cx.models.media.and_then(Media::current) else {
        return;
    };
    if session.playback().controls.allows(command) {
        effects.push(Effect::Media {
            session: session.id(),
            command,
        });
    }
}
