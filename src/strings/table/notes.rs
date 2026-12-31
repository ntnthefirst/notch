//! The notes.

macro_rules! notes {
    ($left:tt $($gathered:tt)*) => {
        gather! { $left $($gathered)*
            /// Shown on the notes page while there are no notes.
            NotesEmpty =>
                "Nog geen notities. Begin gewoon te typen.",
                "No notes yet. Just start typing.";
            /// Stands in for the title of a note that holds no text.
            NotesUntitled => "Zonder titel", "Untitled";
            /// Placeholder in the search field of the notes page.
            NotesSearch => "Zoek in je notities", "Search your notes";
            /// Shown when a search finds no note.
            NotesNoMatch => "Niets gevonden.", "Nothing found.";
            /// Button on a note: keep it on top of the list.
            NotesPin => "Vastmaken", "Pin";
            /// Button on a pinned note.
            NotesUnpin => "Losmaken", "Unpin";
            /// Button on a note: move it to the deleted notes.
            NotesDelete => "Verwijderen", "Delete";
            /// Heading above the deleted notes.
            NotesDeleted => "Verwijderd", "Deleted";
            /// Shown while there are no deleted notes.
            NotesTrashEmpty => "Geen verwijderde notities.", "No deleted notes.";
            /// Button on a deleted note: bring it back.
            NotesRestore => "Terugzetten", "Restore";
            /// Button on a deleted note: delete it for good.
            NotesPurge => "Definitief verwijderen", "Delete forever";
            /// Said before a deleted note is deleted for good.
            NotesPurgeWarning => "Dit kun je niet ongedaan maken.", "You cannot undo this.";
            /// Writing a note failed. It stays in memory and is tried again.
            NotesNotSaved =>
                "Je notitie kon niet opgeslagen worden. Notch probeert het zo opnieuw.",
                "Your note could not be saved. Notch will try again in a moment.";
            NotesNotDeleted =>
                "Je notitie kon niet verwijderd worden.",
                "Your note could not be deleted.";
            NotesNotRestored =>
                "Je notitie kon niet teruggezet worden.",
                "Your note could not be restored.";
            NotesNotPurged =>
                "Je notitie kon niet definitief verwijderd worden.",
                "Your note could not be deleted forever.";
            /// Followed by the number of note files that could not be read.
            NotesSkipped =>
                "Notities die niet gelezen konden worden",
                "Notes that could not be read";
            /// Follows that number: nothing was thrown away.
            NotesSkippedKept =>
                "De bestanden staan nog in je notitiemap.",
                "Their files are still in your notes folder.";
            /// Shown while the notes are being read.
            NotesLoading => "Notities laden", "Loading notes";
            /// Button: start an empty note.
            NotesNew => "Nieuwe notitie", "New note";
            /// The name of the field a note is written in.
            NotesField => "Notitie", "Note";
            /// Placeholder in an empty note while there are others.
            NotesType => "Typ iets", "Type something";
            /// Shown while text from another app is dragged over the page.
            NotesDrop => "Laat los voor een nieuwe notitie", "Drop to make a new note";
            /// Button beside the question whether to delete for good: do not.
            NotesKeep => "Toch niet", "Cancel";
        }
    };
}
