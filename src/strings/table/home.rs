//! The home page and the choice of what it shows.

macro_rules! home {
    ($left:tt $($gathered:tt)*) => {
        gather! { $left $($gathered)*
            /// The widgets of the home page that are not called after a page.
            HomeMusic => "Muziek", "Music";
            /// The widget with the one thing that matters most at the moment.
            HomeNow => "Nu", "Now";
            HomeClock => "Klok", "Clock";
            HomeBattery => "Batterij", "Battery";
            /// What a screen reader calls the surface of a widget. `{}` is the
            /// name of the page it leads to.
            HomeOpen => "{} openen", "Open {}";
            /// Nothing asks for attention: beside the clock, which has the time
            /// already.
            HomeNothingNow => "Niets dringends", "Nothing urgent";
            /// The place of a note while there is none.
            HomeNoNotes => "Nog geen notities", "No notes yet";
            /// The quiet actions of an empty home page.
            HomeNewFocus => "Focus {} min", "Focus {} min";
            HomeNewEvent => "Afspraak", "Event";

            /// The section of the settings.
            PrefsHome => "Start", "Home";
            PrefsHomeLayout => "Indeling", "Layout";
            PrefsHomeLayoutNote =>
                "Automatisch toont wat er nu is. Vast toont wat jij kiest, altijd op dezelfde plek.",
                "Automatic shows what there is right now. Fixed shows what you choose, always in the same place.";
            PrefsHomeFixed => "Vast", "Fixed";
            PrefsHomePlaces => "Plekken", "Places";
            PrefsHomeLeft => "Links", "Left";
            PrefsHomeMiddle => "Midden", "Middle";
            PrefsHomeRight => "Rechts", "Right";
            /// Under the three places.
            PrefsHomeSwap =>
                "Kies je iets dat al ergens staat, dan wisselen die twee van plek.",
                "If you choose something that is already somewhere, the two change places.";
        }
    };
}
