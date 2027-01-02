//! The clipboard history.

macro_rules! clipboard {
    ($left:tt $($gathered:tt)*) => {
        gather! { $left $($gathered)*
            /// Suggestion for a copied link.
            ClipOpenLink => "Link openen", "Open link";
            /// Suggestion for a copied colour that is written as rgb or hsl.
            ClipCopyAsHex => "Kopiëren als hex", "Copy as hex";
            /// Suggestion for a copied colour that is written as hex.
            ClipCopyAsRgb => "Kopiëren als rgb", "Copy as rgb";
            /// Suggestion for a copied sum, shown beside its answer.
            ClipCopyResult => "Uitkomst kopiëren", "Copy result";
            /// Suggestion for a copied date or time.
            ClipAddToCalendar => "In agenda zetten", "Add to calendar";
            /// Suggestion for a copied postal address.
            ClipShowOnMap => "Tonen op kaart", "Show on map";
            /// Shown after a click on an item that left the history meanwhile.
            ClipItemGone => "Dit staat niet meer in je klembord.", "This is no longer in your clipboard.";
            /// Shown when another program keeps the clipboard to itself.
            ClipBusy =>
                "Een andere app gebruikt het klembord. Probeer het opnieuw.",
                "Another app is using the clipboard. Try again.";
            /// Shown when an item is on the clipboard but could not be pasted
            /// into the window the user came from.
            ClipNotPasted =>
                "Plakken lukte niet. Druk zelf op Ctrl+V.",
                "Pasting did not work. Press Ctrl+V yourself.";
            /// Shown when Windows refuses the clipboard. Followed by the code
            /// Windows gave.
            ClipFailed => "Het klembord gebruiken lukt niet.", "The clipboard could not be used.";

            /// The search field of the clipboard page.
            ClipSearch => "Zoek in je klembord", "Search your clipboard";
            ClipSearchPaused => "Gepauzeerd: niets wordt bewaard", "Paused: nothing is kept";
            ClipPause => "Niets meer bewaren", "Stop keeping copies";
            ClipResume => "Weer bewaren", "Keep copies again";
            ClipClearAll => "Alles wissen", "Clear all";
            ClipClearAllHint => "Alles wissen, behalve wat je vastzette", "Clear all except what you pinned";
            ClipPin => "Vastzetten", "Pin";
            ClipUnpin => "Losmaken", "Unpin";
            ClipDelete => "Verwijderen", "Delete";
            ClipDeleteHint => "Verwijderen (Delete)", "Delete (Delete)";
            ClipList => "Gekopieerd", "Copied";
            /// Said by a screen reader after a copy that worked.
            ClipCopied => "Gekopieerd", "Copied";
            /// The page before the app has the history.
            ClipLoading => "Klembord laden", "Loading clipboard";
            ClipEmpty => "Nog niets gekopieerd", "Nothing copied yet";
            ClipEmptyHint => "Wat je kopieert, staat hier.", "What you copy shows up here.";
            ClipPausedEmpty => "Klembord gepauzeerd", "Clipboard paused";
            /// On the home page while the clipboard page is off.
            ClipOffEmpty => "Klembord staat uit", "Clipboard is off";
            ClipPausedHint => "Druk op afspelen om weer te bewaren.", "Press play to keep copies again.";
            ClipNothingFound => "Niets gevonden", "Nothing found";
            ClipNothingFoundHint => "Probeer een ander woord.", "Try another word.";
            ClipFailedTitle => "Klembord", "Clipboard";
            /// A copied picture, followed by its size.
            ClipPicture => "Afbeelding", "Picture";
            ClipJustNow => "zojuist", "just now";
            /// After a number of minutes or hours: how long ago.
            ClipAgo => "geleden", "ago";
            /// The title of a calendar entry made from a copied date.
            ClipAppointment => "Afspraak", "Appointment";
            ClipAdded => "Toegevoegd aan je agenda", "Added to your calendar";
        }
    };
}
