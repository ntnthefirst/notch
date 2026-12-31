//! The shelf that keeps files.

macro_rules! tray {
    ($left:tt $($gathered:tt)*) => {
        gather! { $left $($gathered)*
            /// Drop target for dragged files: put them on the shelf.
            ShelfKeep => "Bewaren", "Keep";
            /// Drop target for dragged files: turn them into another format.
            ShelfConvert => "Omzetten", "Convert";
            /// Drop target for dragged files: offer them to a phone.
            ShelfToPhone => "Naar je telefoon", "To your phone";
            /// Shown on the shelf while nothing is kept.
            ShelfEmpty =>
                "Sleep bestanden naar de bovenrand om ze hier te bewaren.",
                "Drag files to the top edge to keep them here.";
            /// Label on a kept file that is no longer where it was.
            ShelfMissing => "Niet gevonden", "Not found";
            /// Tooltip on such a file.
            ShelfMissingHint =>
                "Dit bestand is verplaatst, verwijderd of staat op een schijf die niet verbonden is.",
                "This file was moved, deleted or is on a drive that is not connected.";
            /// More files were dropped than the shelf still has room for.
            ShelfFull =>
                "Er is geen plaats meer. Haal eerst iets weg.",
                "There is no room left. Take something off first.";
            /// The saved list of kept files made no sense. The files it named are
            /// where they always were.
            ShelfListDamaged =>
                "De lijst met bewaarde bestanden was beschadigd en begint leeg. Je bestanden zelf zijn niet aangeraakt.",
                "The list of kept files was damaged and starts empty. Your files themselves were not touched.";
            /// The saved list is there but cannot be opened.
            ShelfListUnreadable =>
                "De lijst met bewaarde bestanden kon niet gelezen worden.",
                "The list of kept files could not be read.";
            /// Writing the list of kept files failed.
            ShelfListNotSaved =>
                "De lijst met bewaarde bestanden kon niet opgeslagen worden.",
                "The list of kept files could not be saved.";
            /// Files could not be dragged out of the panel.
            ShelfDragFailed => "Slepen is niet gelukt.", "Dragging did not work.";

            /// The tray page while the list of files is still being read.
            TrayLoading => "Bestanden laden", "Loading files";
            /// The tray page without files. Under it stands how to get some there.
            TrayEmpty => "Nog geen bestanden", "No files yet";
            /// Button on the empty tray page: start sharing to get files.
            TrayReceive => "Ontvang van je telefoon", "Get from your phone";
            /// Behind a number.
            TrayFile => "bestand", "file";
            TrayFiles => "bestanden", "files";
            /// Behind the number of files that are chosen.
            TrayChosen => "gekozen", "selected";
            /// After the name of the first of several files.
            TrayAndMore => "en nog {}", "and {} more";
            /// In the place of the size of a folder.
            TrayFolder => "Map", "Folder";
            /// The handle that drags every file out at once, and its tooltip.
            TrayDragAll => "Alles", "Everything";
            TrayDragAllHint => "Sleep hieraan om alles mee te nemen.", "Drag this to take everything along.";
            /// Shows the chosen file large.
            TrayPreview => "Voorbeeld", "Preview";
            TrayPreviewClose => "Voorbeeld sluiten", "Close preview";
            /// Takes files off the list, and its tooltip.
            TrayRemove => "Uit de lijst halen", "Take off the list";
            TrayRemoveHint =>
                "Haal ze uit de lijst. De bestanden zelf blijven staan.",
                "Take them off the list. The files themselves stay.";
            /// Goes back to the files.
            TrayBack => "Terug", "Back";
        }
    };
}
