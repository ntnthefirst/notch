//! What a few parts need of each other. Called after every part has
//! followed what happened, so what they read here is up to date. The window
//! with the settings is not connected yet.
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
/// and wants to know which app is in front during a call, which it reads for itself.
pub fn calls_and_focus(
    _calls: &mut Calls,
    notifications: &mut Notifications,
    focus: &mut Focus,
    with: &mut With<'_>,
) {
    for (app, id) in notifications.take_held() {
        focus.hold(&app, id);
    }
    let released = focus.take_released();
    let holding = focus.holds() && with.settings.focus.hold_notifications;
    notifications.hold_back(holding, &released, with);
    notifications.attend(with);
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
