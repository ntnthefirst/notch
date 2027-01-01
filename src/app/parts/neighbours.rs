//! What a few parts need of each other. Called after every part has
//! followed what happened, so what they read here is up to date.
//!
//! Anything that is not between these parts goes through
//! [`Ask`](super::Ask) instead.

use super::With;
use super::ai::Ai;
use super::calendar::Calendar;
use super::calls::Calls;
use super::clipboard::Clipboard;
use super::focus::Focus;
use super::mail::Mail;
use super::media::Media;
use super::notifications::Notifications;
use super::settings::Settings;
use super::smart::Smart;
use super::updates::Updates;
use crate::app::smart::Facts;
use crate::pages::PageId;
use crate::panel::View;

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

/// Whether the app in front plays a video is for the media part to say, to
/// those who offer to show it.
pub fn video(media: &Media, focus: &mut Focus, smart: &mut Smart, with: &mut With<'_>) {
    let in_front = focus.process().and_then(|process| media.video_in(process));
    focus.set_video(in_front, with);
    if let Some(process) = smart.process() {
        let video = media.video_in(process);
        smart.set_video(video, with);
    }
}

/// Everything that shows by itself, one thing at a time: a reminder of the
/// calendar, and what the smart layer has. Whichever came first stays until
/// it leaves; then a reminder goes before the rest. `room` is whether the
/// small notch has room for what fits the app in front.
pub fn appearances(
    smart: &mut Smart,
    calendar: &mut Calendar,
    ai: &Ai,
    focus: &mut Focus,
    room: bool,
    with: &mut With<'_>,
) {
    if let Some(nudge) = focus.take_nudge() {
        smart.nudge(nudge.app);
    }
    // While the AI page is off the hub holds no open question.
    let questions: Vec<_> = ai.view().open(with.now.ms).collect();
    let open = |view| !matches!(view, View::Small(_));
    let open = with.scene.is_some_and(|scene| open(scene.view));
    let mut facts = Facts {
        now_ms: with.now.ms,
        situation: with.situation,
        questions: &questions,
        nudged: focus.is_nudging(),
        open,
        reads_questions: open && with.host.current() == Some(PageId::Ai),
        taken: false,
    };
    smart.leave(&facts, with);
    calendar.make_way(smart.is_out(), with);
    facts.taken = calendar.is_reminding();
    smart.come(&facts, room, with);
    calendar.make_way(smart.is_out(), with);
}

/// The window with the settings shows how the AI tools are linked, which
/// calendars and mail accounts there are, what was learned and whether
/// there is a newer version, as the parts that own those know it.
pub fn settings(
    settings: &mut Settings,
    ai: &mut Ai,
    calendar: &mut Calendar,
    smart: &mut Smart,
    mail: &mut Mail,
    (updates, clipboard, notifications): (&mut Updates, &Clipboard, &Notifications),
    with: &mut With<'_>,
) {
    let kept = (updates, notifications, clipboard.pinned());
    settings.exchange(ai, calendar, smart, mail, kept, with);
}
