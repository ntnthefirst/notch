//! The notifications of other apps.

macro_rules! notifications {
    ($left:tt $($gathered:tt)*) => {
        gather! { $left $($gathered)*
            /// Shown on the notifications page while the user was never asked
            /// whether the notch may read notifications.
            NotificationsNotAsked =>
                "Notch mag je meldingen nog niet lezen.",
                "Notch may not read your notifications yet.";
            /// Shown on the notifications page after the user said no.
            NotificationsDenied =>
                "Meldingen lezen staat uit. Zet het aan in de instellingen van Windows.",
                "Reading notifications is off. Turn it on in Windows settings.";
            /// Shown when Windows does not hand out notifications at all. Followed
            /// by the code Windows gave.
            NotificationsUnavailable =>
                "Meldingen lezen lukt niet op deze pc.",
                "Reading notifications does not work on this PC.";

            /// The buttons of the notifications page.
            NotificationsAllow => "Toegang geven", "Allow access";
            NotificationsRetry => "Opnieuw proberen", "Try again";
            NotificationsOpen => "Openen", "Open";
            NotificationsMute => "App dempen", "Mute app";
            NotificationsUnmute => "Weer tonen", "Show again";
            NotificationsClear => "Meldingen wissen", "Clear notifications";
            NotificationsHide => "Inhoud verbergen", "Hide content";
            NotificationsShow => "Inhoud tonen", "Show content";
            /// The notifications page while there is nothing on it.
            NotificationsEmpty => "Geen meldingen", "No notifications";
            NotificationsEmptyHint => "Nieuwe verschijnen hier.", "New ones appear here.";
            NotificationsLoading => "Meldingen laden", "Loading notifications";
            /// In place of what notifications say while that is hidden.
            NotificationsHidden => "Inhoud verborgen", "Content hidden";
            /// Before the name of an app whose notifications are muted.
            NotificationsMutedTitle => "Gedempt", "Muted";
            NotificationsMutedHint => "Meldingen van deze app zie je hier niet.",
                "Notifications of this app do not show here.";
            /// After a number: how many notifications.
            NotificationOne => "melding", "notification";
            NotificationMany => "meldingen", "notifications";
            /// What a screen reader calls the list of apps with notifications.
            NotificationsApps => "Apps", "Apps";
        }
    };
}
