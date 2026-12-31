//! What Notch offers by itself, and what it learned from that.

macro_rules! smart {
    ($left:tt $($gathered:tt)*) => {
        gather! { $left $($gathered)*
            /// Offer for a video that plays in a browser.
            OfferSmallScreen => "Klein scherm", "Small screen";
            /// Offer for files selected in Explorer, and for a finished download.
            OfferConvert => "Omzetten", "Convert";
            /// Offer for a document open in Word, Excel or PowerPoint.
            OfferPdf => "Opslaan als PDF", "Save as PDF";
            /// Offer while a meeting app is in front.
            OfferMute => "Microfoon dempen", "Mute microphone";
            /// Offer while a meeting app is in front: the camera mirror.
            OfferMirror => "Spiegel", "Mirror";
            /// Button on the offer for a finished download.
            DownloadOpen => "Openen", "Open";
            /// Button on the offer for a finished download: put it in the tray.
            DownloadKeep => "Bewaren", "Keep";
            /// The cross on what the small notch shows by itself.
            NoticeDismiss => "Niet nu", "Not now";
            /// The nudge back to a focus session on the small notch, where there is
            /// little room.
            NudgeShort => "Terug naar focus?", "Back to focus?";
            /// The tile of the home page, above what can be done for the app in
            /// front.
            TileForApp => "Voor deze app", "For this app";
            /// The microphone on that tile, beside a second button.
            TileMute => "Dempen", "Mute";
            TileUnmute => "Zet aan", "Unmute";
            /// Save as PDF, while no document can be found.
            DocumentNotFound =>
                "Ik vind geen opgeslagen document. Sleep het hierheen.",
                "No saved document was found. Drag it here.";
            /// Save as PDF, while the document has changes that are not saved.
            DocumentNotSaved => "Sla je document eerst op.", "Save your document first.";

            /// Heading on the Privacy page, above the pages each app opens.
            CountersPages => "Pagina's per app", "Pages per app";
            /// Heading on the Privacy page, above the formats each app converts to.
            CountersFormats => "Formaten per app", "Formats per app";
            /// Shown on the Privacy page while no habit has been learned.
            CountersEmpty => "Nog niets geleerd.", "Nothing learned yet.";

            /// Stored data that is something else than expected.
            ImportWrongKind => "Dit zijn geen gegevens van Notch.", "This is not Notch data.";
            /// Stored data that a newer version of the app wrote.
            ImportNewer =>
                "Deze gegevens komen van een nieuwere versie van Notch.",
                "This data comes from a newer version of Notch.";
            /// Followed by the number of the line that cannot be read.
            ImportBadLine => "Deze gegevens zijn beschadigd op regel", "This data is damaged at line";

            /// In the empty search field of the app launcher.
            LauncherHint => "Zoek een app", "Search for an app";
            /// Shown when no app fits what was typed.
            LauncherNothingFound => "Geen app gevonden.", "No app found.";
            /// Shown when Windows would not list the installed apps.
            LauncherListFailed =>
                "De lijst met je apps kon niet geladen worden.",
                "The list of your apps could not be loaded.";

            /// Heading above the actions for the app in front.
            QuickTitle => "Snelle acties", "Quick actions";
            /// Shown when the app in front has no quick actions.
            QuickNone => "Geen snelle acties voor deze app.", "No quick actions for this app.";
            /// Under the small-screen action while the browser plays no video.
            QuickNeedsVideo => "Er speelt geen video.", "No video is playing.";
            /// Under the keep and convert actions while nothing is selected in
            /// Explorer.
            QuickNeedsFiles => "Selecteer eerst bestanden.", "Select files first.";
        }
    };
}
