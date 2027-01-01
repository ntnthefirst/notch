//! The pages, dates and times, the small notch and the home tiles.

macro_rules! pages {
    ($left:tt $($gathered:tt)*) => {
        gather! { $left $($gathered)*
            /// The names of the pages: the tooltips of the page switcher, and the
            /// list of pages in the settings.
            PageHome => "Start", "Home";
            PageCalendar => "Agenda", "Calendar";
            PageMedia => "Media", "Media";
            /// The page with the files that were dragged to the notch.
            PageTray => "Bestanden", "Files";
            PageClipboard => "Klembord", "Clipboard";
            PageNotes => "Notities", "Notes";
            PageCalls => "Gesprekken", "Calls";
            PageNotifications => "Meldingen", "Notifications";
            PageAi => "AI", "AI";
            PageWidgets => "Widgets", "Widgets";
            PageFocus => "Focus", "Focus";
            /// What a screen reader calls the row of page icons.
            PageSwitcher => "Pagina's", "Pages";
            /// The button beside the page icons that keeps the small notch on
            /// screen, and its tooltip once it does.
            NotchPin => "Notch vastzetten", "Keep the notch on screen";
            NotchUnpin => "Notch losmaken", "Let the notch hide";

            /// The days of the week from Monday: as one letter, as the short form
            /// of a calendar, and in full. Words separated by a space.
            WeekdayLetters => "m d w d v z z", "M T W T F S S";
            WeekdaysShort => "ma di wo do vr za zo", "Mon Tue Wed Thu Fri Sat Sun";
            WeekdaysLong =>
                "maandag dinsdag woensdag donderdag vrijdag zaterdag zondag",
                "Monday Tuesday Wednesday Thursday Friday Saturday Sunday";
            /// The months from January, short and in full. Words separated by a
            /// space.
            MonthsShort =>
                "jan feb mrt apr mei jun jul aug sep okt nov dec",
                "Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec";
            MonthsLong =>
                "januari februari maart april mei juni juli augustus september oktober november december",
                "January February March April May June July August September October November December";
            /// Before a length of time until something starts: "over 5 min".
            TimeIn => "over", "in";
            /// After a number of minutes, and of hours.
            UnitMinutes => "min", "min";
            UnitHours => "u", "h";
            /// In place of a countdown, once the thing has started.
            TimeNow => "nu", "now";
            /// Before the time of something that takes place the day after.
            TimeTomorrow => "morgen", "tomorrow";
            /// In place of the times of something that takes the whole day.
            TimeAllDay => "Hele dag", "All day";
            /// Before the time at which something ends: "tot 15:00".
            TimeUntil => "tot", "until";

            /// What a screen reader calls the small notch: using it opens the
            /// panel.
            SmallOpen => "Notch openen", "Open Notch";
            /// What a screen reader calls the bar that shows the volume on the
            /// small notch while the wheel changes it.
            SmallVolume => "Volume", "Volume";

            /// Above the clock on the tile of the home page.
            TileToday => "Vandaag", "Today";
            /// Above a meeting that is about to start, and one that has started.
            TileMeetingSoon => "Zo meteen", "Coming up";
            TileMeetingStarted => "Begonnen", "Started";
            /// Above a call that is going on.
            TileCall => "In gesprek", "On a call";
            /// Above a countdown.
            TileTimer => "Timer", "Timer";
            /// Under the time left of a session or a countdown that is paused.
            TilePaused => "Gepauzeerd", "Paused";
            /// Under a call whose camera is on.
            TileCameraOn => "Camera aan", "Camera on";
            /// Button on the tile of a meeting. Its tooltip names the service.
            MeetingJoin => "Deelnemen", "Join";
            /// Button on the tile of a call: brings the app of the call to the
            /// front.
            CallReturn => "Naar gesprek", "Back to call";
        }
    };
}
