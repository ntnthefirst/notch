//! What a few parts need of each other. Called after every part has
//! followed what happened, so what they read here is up to date. Nothing
//! is exchanged yet: none of these parts is connected.
//!
//! Anything that is not between these parts goes through
//! [`Ask`](super::Ask) instead.

use super::With;
use super::ai::Ai;
use super::calendar::Calendar;
use super::calls::Calls;
use super::focus::Focus;
use super::notifications::Notifications;
use super::settings::Settings;
use super::smart::Smart;

/// A focus session holds notifications back and lets them go at its end,
/// and wants to know which app is in front during a call.
pub fn calls_and_focus(
    _calls: &mut Calls,
    _notifications: &mut Notifications,
    _focus: &mut Focus,
    _with: &mut With<'_>,
) {
}

/// The window with the settings shows how the AI tools are linked, which
/// calendars there are and what was learned, as the parts that own those
/// know it.
pub fn settings(
    settings: &mut Settings,
    ai: &mut Ai,
    calendar: &mut Calendar,
    smart: &mut Smart,
    with: &mut With<'_>,
) {
    settings.exchange(ai, calendar, smart, with);
}
