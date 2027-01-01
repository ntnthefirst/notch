//! The calendars, their events and reminders.

macro_rules! calendar {
    ($left:tt $($gathered:tt)*) => {
        gather! { $left $($gathered)*
            /// A calendar link gave more data than the app will read.
            CalendarTooLarge => "Deze agenda is te groot om te laden.",
                "This calendar is too large to load.";
            /// A calendar link gave something that is not a calendar.
            CalendarNotACalendar => "Op deze link staat geen agenda.",
                "There is no calendar behind this link.";
            /// The event to change or remove is not there.
            CalendarEventGone => "Deze afspraak bestaat niet meer.", "This event no longer exists.";
            /// The subscribed calendar to change or remove is not there.
            CalendarGone => "Deze agenda bestaat niet meer.", "This calendar no longer exists.";
            /// An event was entered with its end before its start.
            CalendarEndBeforeStart => "Het einde ligt voor het begin.",
                "The end is before the start.";
            /// The user's own calendar holds as many events as it can.
            CalendarFull => "Je agenda zit vol.", "Your calendar is full.";
            /// No more calendars can be subscribed to.
            CalendarTooMany => "Je kunt geen agenda's meer toevoegen.",
                "You cannot add more calendars.";

            /// A file of the calendar could not be understood and was set aside.
            CalendarFileDamaged =>
                "Je agenda kon niet gelezen worden. Het bestand is apart gezet.",
                "Your calendar could not be read. The file was set aside.";
            /// A file of the calendar is there but could not be opened.
            CalendarFileUnreadable => "Je agenda kon niet geopend worden.",
                "Your calendar could not be opened.";
            /// The link of a subscribed calendar was sealed by another user or PC.
            CalendarLinkLost =>
                "De link van deze agenda is niet meer leesbaar. Voeg de agenda opnieuw toe.",
                "The link of this calendar can no longer be read. Add the calendar again.";
            CalendarSaveFailed => "Je agenda kon niet bewaard worden.",
                "Your calendar could not be saved.";
            /// A subscribed calendar could not be refreshed: no network.
            CalendarSyncOffline => "Geen verbinding. Deze agenda wordt later bijgewerkt.",
                "No connection. This calendar will update later.";
            CalendarSyncTimeout => "Deze agenda reageert te traag.",
                "This calendar takes too long to answer.";
            CalendarSyncNotSecure => "Deze agenda is niet veilig te bereiken.",
                "This calendar cannot be reached securely.";
            /// The link leads to this computer or the user's own network.
            CalendarSyncLocal => "Deze agenda staat op je eigen netwerk. Dat mag niet.",
                "This calendar is on your own network. That is not allowed.";
            /// The link is not an address the app can ask.
            CalendarSyncBadLink => "De link van deze agenda klopt niet. Kijk hem na.",
                "The link of this calendar is not valid. Check it.";
            /// The server no longer gives the calendar to whoever has this link.
            CalendarSyncGone => "Deze agenda is niet meer te vinden. Kijk de link na.",
                "This calendar can no longer be found. Check the link.";
            CalendarSyncServer => "De server van deze agenda geeft een fout.",
                "The server of this calendar reports an error.";
            CalendarSyncFailed => "Deze agenda kon niet bijgewerkt worden.",
                "This calendar could not be updated.";
            /// On the button that opens the meeting of an event.
            JoinTeams => "Deelnemen via Teams", "Join on Teams";
            JoinZoom => "Deelnemen via Zoom", "Join on Zoom";
            JoinMeet => "Deelnemen via Google Meet", "Join on Google Meet";
            JoinWebex => "Deelnemen via Webex", "Join on Webex";
            JoinJitsi => "Deelnemen via Jitsi", "Join on Jitsi";
            JoinWhereby => "Deelnemen via Whereby", "Join on Whereby";

            /// The home page while there is no calendar at all.
            CalendarNone => "Geen agenda", "No calendar";
            CalendarNoneHint => "Voeg er een toe bij Instellingen.", "Add one in Settings.";
            /// The home page while the calendars are fetched for the first time.
            CalendarLoading => "Agenda laden", "Loading calendar";
            /// The home page when nothing is left in the calendar this week.
            CalendarNothingThisWeek => "Niets meer deze week", "Nothing else this week";

            /// What a screen reader calls the days of the calendar page.
            CalendarDays => "Dagen", "Days";
            /// Unfolds the strip of days into the month, and folds it up again.
            CalendarUnfold => "Hele maand", "Whole month";
            CalendarFold => "Alleen de dagen", "Only the days";
            /// Brings the calendar back to today.
            CalendarToToday => "Naar vandaag", "Back to today";
            /// The month before the one that shows, and the one after.
            CalendarEarlier => "Vorige maand", "Previous month";
            CalendarLater => "Volgende maand", "Next month";
            /// A day with nothing on it: today, and any other.
            CalendarNothingToday => "Niets vandaag", "Nothing for today";
            CalendarNothingThatDay => "Niets op deze dag", "Nothing on this day";
            /// Leads to the settings while no calendar was added by its link.
            CalendarAdd => "Agenda toevoegen", "Add a calendar";
            /// Fetches the calendars now.
            CalendarRefresh => "Nu bijwerken", "Refresh now";
            /// From one event back to the agenda of the day.
            CalendarBack => "Terug", "Back";
            /// The line in which an event is typed, and an example in it.
            EntryName => "Nieuwe afspraak", "New event";
            EntryExample => "morgen 14u30 tandarts", "tomorrow 2:30pm dentist";
            /// What a screen reader calls what the line is read as.
            EntryPreview => "Zo komt het in je agenda", "This is what goes in your calendar";
            /// In place of the title while the line only says when.
            EntryNoTitle => "Wat ga je doen?", "What is it?";
            EntryAdd => "Toevoegen", "Add";
            EntrySave => "Bewaren", "Save";
            /// In place of the title of an event that has none.
            EventUntitled => "Zonder titel", "No title";
            EventEdit => "Aanpassen", "Edit";
            EventDelete => "Verwijderen", "Delete";
            /// What of a repeating event to delete.
            EventDeleteOne => "Alleen deze", "Only this one";
            EventDeleteAll => "Hele reeks", "Whole series";
            /// Before the title of what was just deleted, and the way back.
            EventDeleted => "Verwijderd:", "Deleted:";
            EventUndo => "Herstellen", "Undo";
            /// The time something that is going on still takes, in the place of {}.
            TimeLeft => "nog {}", "{} left";
            /// How often something repeats.
            RepeatDay => "elke dag", "every day";
            RepeatWeek => "elke week", "every week";
            RepeatMonth => "elke maand", "every month";
            RepeatYear => "elk jaar", "every year";
            /// Before a number of those: "elke 2 weken".
            RepeatEvery => "elke", "every";
            RepeatDays => "dagen", "days";
            RepeatWeeks => "weken", "weeks";
            RepeatMonths => "maanden", "months";
            RepeatYears => "jaar", "years";
            /// After how many times it takes place in all.
            RepeatTimes => "keer", "times";
            /// What a to-do is called, beside its day and on the switch.
            TaskName => "Taak", "To-do";
            /// The first word of the line that makes a to-do.
            TaskWord => "taak", "todo";
            /// Beside a to-do of an earlier day that is still open.
            TaskOverdue => "Te laat", "Overdue";
            TaskTick => "Afvinken", "Mark as done";
            TaskUntick => "Weer openzetten", "Mark as not done";
            /// What is on a day, after a number: for a screen reader.
            CountEventOne => "afspraak", "event";
            CountEventMany => "afspraken", "events";
            CountTaskOne => "taak", "to-do";
            CountTaskMany => "taken", "to-dos";
            /// When something was last fetched, in the place of {}.
            SyncedAt => "Bijgewerkt om {}", "Updated at {}";
            SyncBusy => "Bezig met bijwerken", "Updating";
            /// When to warn before an event. The first is for not at all.
            ReminderName => "Herinnering", "Reminder";
            ReminderNone => "Uit", "Off";
            ReminderAtStart => "Bij start", "At start";
            ReminderTenMinutes => "10 min", "10 min";
            ReminderHour => "1 u", "1 h";
            /// The same for a whole day: at nine that morning, or at nine in the
            /// morning of the day before.
            ReminderMorning => "Die ochtend", "That morning";
            ReminderDayBefore => "Dag ervoor", "Day before";
            /// The two buttons of a reminder that shows on the small notch.
            ReminderSnooze => "Over 5 minuten weer", "Again in 5 minutes";
            ReminderSeen => "Gezien", "Got it";
        }
    };
}
