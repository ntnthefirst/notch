//! Focus sessions, the timer and the system view beside them.

macro_rules! focus {
    ($left:tt $($gathered:tt)*) => {
        gather! { $left $($gathered)*
            /// The gentle nudge when a distracting app stays in front during focus.
            FocusNudge => "Terug naar je focus?", "Back to your focus?";
            /// Label in the summary of a focus session, before the focused time.
            FocusFocused => "Gefocust", "Focused";
            /// Label in the summary of a focus session, before the number of pauses.
            FocusPauses => "Pauzes", "Pauses";
            /// Label in the summary of a focus session, before the number of
            /// notifications that were held back.
            FocusHeld => "Bewaarde meldingen", "Held notifications";
            /// Label in the summary of a focus session, before the number of nudges.
            FocusNudges => "Duwtjes", "Nudges";

            /// The focus page: the switch between its two views, for a screen reader.
            FocusViews => "Weergave", "View";
            /// The view of the focus page with volume, apps and quick actions.
            FocusViewSystem => "Systeem", "System";
            /// Buttons of a focus session and a timer.
            FocusStart => "Start", "Start";
            FocusPause => "Pauze", "Pause";
            FocusResume => "Verder", "Resume";
            FocusExtend => "+10 min", "+10 min";
            FocusStop => "Stop", "Stop";
            /// Closes the summary of a session or a timer that ran out.
            FocusDone => "Klaar", "Done";
            /// Under the length of a session that has not started.
            FocusReady => "Klaar om te starten", "Ready to start";
            /// The choice of a length, for a screen reader.
            FocusLength => "Duur", "Length";
            /// The ring of a session, for a screen reader.
            FocusProgress => "Voortgang", "Progress";
            /// Above the summary of a session.
            FocusOver => "Sessie klaar", "Session done";
            FocusStopped => "Gestopt", "Stopped";
            FocusSummary => "Samenvatting", "Summary";
            /// What a session does, before one starts.
            FocusDuring => "Tijdens een sessie", "During a session";
            FocusWaits => "Meldingen wachten", "Notifications wait";
            FocusDrift => "Een duwtje bij afleiding", "A nudge if you drift";
            /// Under the number of held notifications.
            FocusHeldLater => "Je ziet ze na je sessie.", "You see them afterwards.";
            /// From a nudge, to the app that was in front before.
            FocusBack => "Terug", "Back";
            /// Puts a nudge away.
            FocusIgnore => "Negeer", "Ignore";
            /// The timer while none runs.
            TimerPick => "Kies de minuten.", "Pick the minutes.";
            /// The timer that ran out.
            TimerOver => "Tijd!", "Time!";
            /// Before the slider of the only screen that can be dimmed.
            SystemBrightness => "Helderheid", "Brightness";
            /// The button beside the volume.
            SystemMute => "Dempen", "Mute";
            SystemUnmute => "Geluid aan", "Unmute";
            /// The quick action while the microphone is muted.
            SystemUnmuteMicrophone => "Microfoon aanzetten", "Unmute microphone";
            /// A PC without sound, screens to dim or a battery.
            SystemNothing => "Hier valt niets te regelen.", "Nothing to adjust here.";
            /// The list of the launcher, for a screen reader.
            SystemApps => "Apps", "Apps";
            SystemAppsLoading => "Apps laden", "Loading apps";
        }
    };
}
