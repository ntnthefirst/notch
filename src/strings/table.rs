//! The text table. Each entry holds the Dutch sentence, then the English one,
//! so a text cannot exist in only one language.

use super::Lang;

macro_rules! texts {
    ($($(#[$doc:meta])* $key:ident => $nl:literal, $en:literal;)+) => {
        /// A sentence the app can show.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Text {
            $($(#[$doc])* $key,)+
        }

        impl Text {
            /// Every text, for tests that check the whole table.
            pub const ALL: &'static [Self] = &[$(Self::$key,)+];

            /// This text in the given language.
            pub const fn get(self, lang: Lang) -> &'static str {
                match (self, lang) {
                    $(
                        (Self::$key, Lang::Nl) => $nl,
                        (Self::$key, Lang::En) => $en,
                    )+
                }
            }
        }
    };
}

texts! {
    /// Followed by the option that was not understood.
    UnknownOption => "Onbekende optie", "Unknown option";
    /// Followed by the option that came without its value.
    MissingValue => "Deze optie mist een waarde", "This option needs a value";
    /// Shown when the app cannot start at all.
    StartFailed => "Notch kon niet starten.", "Notch could not start.";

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

    /// The settings file made no sense, so the defaults are in use again.
    /// Followed by the name of the copy that was kept of the old file.
    SettingsDamagedKept =>
        "Je instellingen waren beschadigd. Notch gebruikt weer de standaard. Het oude bestand is bewaard als",
        "Your settings were damaged. Notch is back on the defaults. The old file was kept as";
    /// The same, when no copy of the old file could be made.
    SettingsDamaged =>
        "Je instellingen waren beschadigd. Notch gebruikt weer de standaard.",
        "Your settings were damaged. Notch is back on the defaults.";
    /// The settings file is there but cannot be opened.
    SettingsUnreadable =>
        "Je instellingen konden niet gelezen worden. Notch gebruikt voorlopig de standaard.",
        "Your settings could not be read. Notch uses the defaults for now.";
    /// Writing the settings file failed.
    SettingsNotSaved =>
        "Je instellingen konden niet opgeslagen worden.",
        "Your settings could not be saved.";

    /// A shortcut that is empty or holds only keys such as Ctrl and Alt.
    ShortcutNeedsKey =>
        "Een sneltoets heeft een gewone toets nodig, zoals de N in Ctrl+Alt+N.",
        "A shortcut needs a regular key, like the N in Ctrl+Alt+N.";
    ShortcutOneKey =>
        "Een sneltoets kan maar één gewone toets hebben.",
        "A shortcut can have only one regular key.";
    ShortcutNeedsModifier =>
        "Een sneltoets heeft Ctrl, Alt of de Windows-toets nodig.",
        "A shortcut needs Ctrl, Alt or the Windows key.";
    /// Followed by the key that was not understood.
    ShortcutUnknownKey =>
        "Deze toets kan niet in een sneltoets",
        "This key cannot be used in a shortcut";
    /// Followed by the characters the shortcut takes away, each with the
    /// keyboard layout it is on.
    ShortcutSwallows =>
        "Ctrl+Alt is hetzelfde als AltGr. Met deze sneltoets kun je dit niet meer typen",
        "Ctrl+Alt is the same as AltGr. With this shortcut you can no longer type";
    LayoutBelgian => "Belgisch AZERTY", "Belgian AZERTY";
    LayoutUsInternational => "VS internationaal", "US International";
    /// Followed by the shortcut that could not be claimed.
    ShortcutTaken =>
        "Een ander programma gebruikt deze sneltoets al",
        "Another program already uses this shortcut";
    /// Followed by the shortcut that two actions of the app share.
    ShortcutDuplicate =>
        "Deze sneltoets gebruik je al voor iets anders",
        "You already use this shortcut for something else";
    /// Followed by the shortcut and the error code of Windows.
    ShortcutRefused =>
        "Windows kon deze sneltoets niet instellen",
        "Windows could not set this shortcut";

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

    /// Title of the page a phone opens to exchange files.
    PhoneTitle => "Bestanden delen met je pc", "Share files with your PC";
    /// Warning on the phone page. The link is plain http.
    PhoneNotEncrypted =>
        "Deze verbinding is niet versleuteld. Wie op hetzelfde wifi-netwerk zit, kan meekijken. Gebruik dit alleen op een netwerk dat je vertrouwt.",
        "This connection is not encrypted. Anyone on the same Wi-Fi network can look in. Only use this on a network you trust.";
    /// Heading above the files the phone can download.
    PhoneFromPc => "Van je pc", "From your PC";
    PhoneNothingOffered => "Er staat niets klaar om te downloaden.", "Nothing is waiting to be downloaded.";
    PhoneDownload => "Downloaden", "Download";
    /// Heading above the part where the phone sends files.
    PhoneToPc => "Naar je pc", "To your PC";
    PhoneChooseFiles => "Kies bestanden", "Choose files";
    /// A file that is queued behind another one.
    PhoneWaiting => "Wacht op zijn beurt", "Waiting for its turn";
    PhoneSending => "Bezig met versturen", "Sending";
    PhoneSent => "Verstuurd", "Sent";
    PhoneSendFailed => "Versturen is mislukt. Probeer het opnieuw.", "Sending failed. Try again.";
    PhoneTooLarge => "Dit bestand is te groot.", "This file is too large.";
    /// Shown on the phone when the PC no longer answers.
    PhoneStopped =>
        "Delen is gestopt. Open Notch op je pc om opnieuw te beginnen.",
        "Sharing has stopped. Open Notch on your PC to start again.";
    PhoneNeedsScript => "Zet JavaScript aan om deze pagina te gebruiken.", "Turn on JavaScript to use this page.";
    /// File name for a received file that came without a usable name.
    PhoneUnnamedFile => "bestand", "file";
    /// Shown on the PC when no network address can be shared.
    PhoneNoNetwork =>
        "Geen wifi of netwerk gevonden. Verbind je pc en probeer het opnieuw.",
        "No Wi-Fi or network found. Connect your PC and try again.";
    PhoneStartFailed => "Delen kon niet starten.", "Sharing could not start.";
    PhoneFolderFailed =>
        "De map voor ontvangen bestanden kan niet gebruikt worden.",
        "The folder for received files cannot be used.";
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
    /// Shown after a click on a notification whose app Windows does not
    /// list.
    AppNotFound => "Windows vindt deze app niet.", "Windows cannot find this app.";
    /// Shown after a click on a notification whose app did not start.
    /// Followed by the code Windows gave.
    AppOpenFailed => "Deze app openen lukt niet.", "This app could not be opened.";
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
    /// After the user linked an AI tool.
    AiLinked => "Gekoppeld.", "Linked.";
    /// Linked, but the tool's own hook setting could not take ours.
    AiLinkedWithoutHooks =>
        "Gekoppeld, maar zonder sessiestatus: die instelling is al in gebruik of onleesbaar.",
        "Linked, but without session status: that setting is already in use or cannot be read.";
    /// After the user unlinked an AI tool.
    AiUnlinked => "Ontkoppeld.", "Unlinked.";
    /// Unlinked, but entries the user edited were not removed.
    AiUnlinkedPartly =>
        "Ontkoppeld. Wat je zelf hebt aangepast, is blijven staan.",
        "Unlinked. What you changed yourself was left in place.";
    /// Unlinking a tool that was not linked.
    AiNoLink => "Er was geen koppeling.", "There was no link.";
    /// The AI tool the user wants to link is not installed.
    AiToolMissing => "Dit programma staat niet op deze pc.", "This program is not on this PC.";
    /// Linking a tool that is linked already.
    AiAlreadyLinked => "Dit programma is al gekoppeld.", "This program is already linked.";
    /// The tool's settings hold an entry named notch that Notch did not make.
    AiLinkOccupied =>
        "Dit programma heeft al een eigen instelling met de naam notch; Notch blijft ervan af.",
        "This program already has its own entry named notch; Notch leaves it alone.";
    /// The tool's settings file is not something Notch can safely edit.
    AiLinkUnreadable =>
        "Notch kan de instellingen van dit programma niet lezen en laat ze met rust.",
        "Notch cannot read this program's settings and leaves them alone.";
    /// The tool's settings file changed while Notch worked on it.
    AiLinkChanged =>
        "De instellingen van dit programma veranderden net. Probeer het nog eens.",
        "This program's settings just changed. Try again.";
    /// Writing the tool's settings file failed.
    AiLinkNotSaved => "Opslaan lukte niet. Probeer het nog eens.", "Saving failed. Try again.";
    /// The thread that links is gone.
    AiLinksGone => "Koppelen lukt nu niet. Start Notch opnieuw.",
        "Linking does not work right now. Restart Notch.";
    /// Notch's own record of what it added cannot be read or written.
    AiLinkNoRecord =>
        "Notch kan zijn eigen gegevens niet lezen of opslaan.",
        "Notch cannot read or save its own data.";
    /// Choices on the Convert page: what the files can be turned into.
    ConvertToJpeg => "JPG", "JPG";
    ConvertToPng => "PNG", "PNG";
    ConvertToBmp => "BMP", "BMP";
    ConvertToTiff => "TIFF", "TIFF";
    ConvertToGif => "GIF", "GIF";
    /// Several pictures become the pages of one PDF.
    ConvertToPdf => "PDF", "PDF";
    ConvertToZip => "ZIP", "ZIP";
    /// Every page of a PDF becomes a picture.
    ConvertPagesToJpeg => "Pagina's als JPG", "Pages as JPG";
    ConvertPagesToPng => "Pagina's als PNG", "Pages as PNG";
    /// Several PDFs become one.
    ConvertMerge => "Samenvoegen", "Merge";
    /// Every page of a PDF becomes a PDF of its own.
    ConvertSplit => "Splitsen", "Split";
    /// A PDF becomes a document that Word can change.
    ConvertToWord => "Word", "Word";
    ConvertToMp4 => "MP4", "MP4";
    ConvertToMp3 => "MP3", "MP3";
    ConvertToM4a => "M4A", "M4A";
    ConvertToWav => "WAV", "WAV";
    ConvertToFlac => "FLAC", "FLAC";
    /// Only the sound of a video is kept.
    ConvertSoundToMp3 => "Geluid als MP3", "Sound as MP3";
    ConvertSoundToM4a => "Geluid als M4A", "Sound as M4A";
    ConvertSoundToWav => "Geluid als WAV", "Sound as WAV";
    ConvertSoundToFlac => "Geluid als FLAC", "Sound as FLAC";

    /// A conversion that went wrong without a clearer reason.
    ConvertFailed => "Omzetten is mislukt.", "The conversion failed.";
    /// A conversion that was started without any file.
    ConvertNothing => "Er is niets om om te zetten.", "There is nothing to convert.";
    /// The folder of the original does not take new files.
    ConvertCannotWrite =>
        "Notch kan in deze map niet schrijven.",
        "Notch cannot write in this folder.";
    /// A helper program ran into its time limit.
    ConvertTooSlow => "Dit duurde te lang en is gestopt.", "This took too long and was stopped.";
    /// Windows normally ships with tar.exe, which makes the ZIP.
    ConvertNoTar =>
        "Zippen lukt niet: tar.exe ontbreekt in Windows.",
        "Cannot zip: tar.exe is missing from Windows.";
    /// tar.exe reads names in the legacy code page of the PC.
    ConvertZipNames =>
        "Zippen lukt niet: een naam heeft tekens die tar.exe niet kent.",
        "Cannot zip: a name has characters that tar.exe does not know.";
    ConvertZipTooMany =>
        "Dat zijn te veel bestanden voor één ZIP.",
        "That is too many files for one ZIP.";
    ConvertZipFailed =>
        "Het ZIP-bestand kon niet gemaakt worden.",
        "The ZIP file could not be made.";
    /// The original is gone, locked or not ours to read.
    ConvertCannotRead =>
        "Dit bestand kan niet gelezen worden.",
        "This file cannot be read.";
    /// No codec on this PC knows the picture.
    ConvertPictureUnknown =>
        "Windows kan deze afbeelding niet openen.",
        "Windows cannot open this picture.";
    /// The PDF does not follow the rules of its format.
    ConvertPdfDamaged => "Deze PDF is beschadigd.", "This PDF is damaged.";
    /// The contents of the PDF are encrypted, with or without a password.
    ConvertPdfLocked =>
        "Deze PDF is beveiligd en kan niet bewerkt worden.",
        "This PDF is protected and cannot be changed.";
    ConvertPdfTooLarge => "Deze PDF is te groot.", "This PDF is too large.";
    /// Splitting a PDF of one page would only copy it.
    ConvertPdfOnePage =>
        "Deze PDF heeft maar één pagina.",
        "This PDF has only one page.";
    /// The name of a file made by merging, before its extension.
    ConvertMergedName => "Samengevoegd", "Merged";
    /// The reader of Windows, which draws the pages, refuses the file.
    ConvertPdfNoView =>
        "Windows kan deze PDF niet openen.",
        "Windows cannot open this PDF.";
    /// Windows has no part that reads the sound or video, or none that
    /// writes the format that was asked.
    ConvertNoCodec =>
        "Windows heeft geen codec voor dit formaat.",
        "Windows has no codec for this format.";
    /// Sound was asked from a video that has none.
    ConvertNoSound => "Deze video heeft geen geluid.", "This video has no sound.";
    /// Sound or video that Windows starts on and then gives up on.
    ConvertMediaFailed =>
        "Windows kon dit bestand niet omzetten.",
        "Windows could not convert this file.";
    /// Office documents need Office or LibreOffice to become a PDF.
    ConvertNoOffice =>
        "Hiervoor heb je Office of LibreOffice nodig.",
        "You need Office or LibreOffice for this.";
    /// Beside the choices for an office document that lack the usual one.
    ConvertPdfNeedsOffice =>
        "Voor PDF heb je Office of LibreOffice nodig.",
        "For PDF you need Office or LibreOffice.";
    /// The office program did not answer in time, most often because it
    /// waits for an answer to a question that nobody can see.
    ConvertOfficeBusy =>
        "Office is bezig of vroeg iets. Probeer het nog eens.",
        "Office is busy or asked something. Try again.";
    /// The document asks for a password.
    ConvertProtected =>
        "Dit bestand is beveiligd met een wachtwoord.",
        "This file is protected with a password.";
    /// The office program opened but could not make the result.
    ConvertOfficeFailed =>
        "Office kon dit bestand niet omzetten.",
        "Office could not convert this file.";
    ConvertDiskFull =>
        "Er is niet genoeg schijfruimte.",
        "There is not enough disk space.";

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
    /// The list of programs that start with Windows could not be read or
    /// changed. Followed by the error code of Windows.
    AutostartFailed =>
        "Opstarten met Windows kon niet worden aangepast.",
        "Starting with Windows could not be changed.";
    /// The switch stays off: the entry under the app's name is not ours.
    AutostartNameTaken =>
        "Een ander programma start al op onder de naam Notch.",
        "Another program already starts under the name Notch.";

    /// Menu of the tray icon: open the panel.
    TrayOpen => "Openen", "Open";
    /// Menu of the tray icon: tuck the panel away.
    TrayHide => "Verbergen", "Hide";
    /// Menu of the tray icon: bring a hidden panel back.
    TrayRestore => "Weer tonen", "Show again";
    TraySettings => "Instellingen", "Settings";
    /// Menu of the tray icon: end the app.
    TrayQuit => "Afsluiten", "Quit";
    /// What the tray icon says when the mouse rests on it.
    TrayTooltip => "Notch", "Notch";
    TrayTooltipHidden => "Notch is verborgen", "Notch is hidden";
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
    /// Stands where a widget has no value to show.
    WidgetNoValue => "\u{2014}", "\u{2014}";
    WidgetYes => "ja", "yes";
    WidgetNo => "nee", "no";
    /// Short forms after a rounded number: 12k, 3,4 mln.
    NumberThousand => "k", "k";
    NumberMillion => "mln", "M";
    NumberBillion => "mld", "B";
    NumberTrillion => "bln", "T";

    /// A widget file that is not JSON. Followed by the line number.
    WidgetNotJson =>
        "Dit is geen geldige JSON. Kijk bij regel",
        "This is not valid JSON. Look at line";
    WidgetTooLarge => "De widget is te groot.", "The widget is too large.";
    // What is wrong with one field of a widget. Each follows the path of
    // the field, as in "elements[0].value: moet tekst zijn".
    WidgetNeedsObject => "moet een object zijn", "must be an object";
    WidgetNeedsText => "moet tekst zijn", "must be text";
    WidgetNeedsNumber => "moet een getal zijn", "must be a number";
    WidgetNeedsWhole => "moet een geheel getal zijn", "must be a whole number";
    WidgetNeedsList => "moet een lijst zijn", "must be a list";
    WidgetMissing => "ontbreekt", "is missing";
    WidgetUnknownField => "is een onbekend veld", "is an unknown field";
    WidgetEmpty => "mag niet leeg zijn", "must not be empty";
    /// Followed by the highest number of characters.
    WidgetTooLong =>
        "heeft te veel tekens, hoogstens",
        "has too many characters, at most";
    /// Followed by the highest number of items.
    WidgetTooMany => "heeft te veel items, hoogstens", "has too many items, at most";
    /// Followed by the lowest and the highest value.
    WidgetRange => "valt buiten het bereik", "is outside the range";
    /// Followed by the values that are allowed.
    WidgetOneOf => "moet een van deze zijn:", "must be one of:";
    WidgetCharacters =>
        "bevat tekens die niet kunnen",
        "contains characters that are not allowed";
    WidgetBadId =>
        "mag alleen kleine letters, cijfers, - en _ bevatten",
        "may only contain lowercase letters, digits, - and _";
    WidgetBadName =>
        "moet een naam zijn in kleine letters, cijfers en _",
        "must be a name in lowercase letters, digits and _";
    WidgetOpenOrAction =>
        "heeft open of action nodig, niet allebei",
        "needs open or action, not both";
    WidgetNeedsSource =>
        "gebruikt gegevens, maar de widget heeft geen bron",
        "uses data, but the widget has no source";
    WidgetNoRefresh =>
        "kan alleen met een bron die ververst",
        "only works with a source that refreshes";
    WidgetNeedsChecklist =>
        "kan alleen met de bron checklist",
        "only works with the checklist source";
    WidgetNoChecks =>
        "heeft minstens een item met check nodig",
        "needs at least one item with check";
    WidgetDuplicate => "komt twee keer voor", "appears twice";
    WidgetTooDeep => "is te diep genest", "is nested too deeply";
    WidgetBadDate =>
        "moet een datum zijn zoals 2027-01-31 of 2027-01-31T09:30",
        "must be a date like 2027-01-31 or 2027-01-31T09:30";
    WidgetDateOrder => "moet voor de einddatum liggen", "must be before the end date";
    WidgetLanguages => "heeft zowel nl als en nodig", "needs both nl and en";
    WidgetOnePlaceholder =>
        "moet een getal zijn of precies een {{pad}}",
        "must be a number or exactly one {{path}}";
    WidgetNewer =>
        "is van een nieuwere versie van Notch",
        "is from a newer version of Notch";
    WidgetMinMax => "moet kleiner zijn dan max", "must be smaller than max";

    TemplateUnclosed => "heeft een {{ zonder }}", "has a {{ without }}";
    TemplateBadPath => "heeft een pad dat niet klopt", "has a path that is not valid";
    TemplateUnknownFilter =>
        "gebruikt een filter dat niet bestaat",
        "uses a filter that does not exist";
    TemplateBadArgument =>
        "geeft een filter een waarde die niet kan",
        "gives a filter a value it cannot take";
    TemplateUnknownParam =>
        "gebruikt een parameter die niet bestaat",
        "uses a parameter that does not exist";
    TemplateTooMany => "heeft te veel {{...}}", "has too many {{...}}";
    TemplateParamFilter =>
        "kan geen filter op een parameter zetten",
        "cannot put a filter on a parameter";
    TemplateDataHere =>
        "kan hier geen gegevens gebruiken, alleen parameters",
        "cannot use data here, only parameters";

    UrlTooLong => "is een te lange link", "is too long a link";
    UrlNotHttps => "moet met https:// beginnen", "must start with https://";
    UrlCredentials =>
        "mag geen gebruikersnaam of wachtwoord bevatten",
        "must not contain a user name or password";
    UrlBadHost => "heeft een adres dat niet klopt", "has an address that is not valid";
    UrlLocal =>
        "wijst naar deze computer of je eigen netwerk",
        "points to this computer or your own network";
    UrlBadPort => "heeft een poort die niet klopt", "has a port that is not valid";
    UrlBadCharacter =>
        "bevat tekens die niet in een link kunnen",
        "contains characters that cannot be in a link";
    UrlFragment => "mag geen # bevatten", "must not contain a #";
    UrlDots =>
        "mag geen . of .. als deel van het pad hebben",
        "must not have . or .. as a part of the path";

    SourceTimeout => "De bron antwoordde niet op tijd.", "The source did not answer in time.";
    SourceTooLarge => "De bron stuurde te veel gegevens.", "The source sent too much data.";
    SourceUnreachable => "De bron is niet bereikbaar.", "The source cannot be reached.";
    SourceInsecure =>
        "De verbinding met de bron is niet veilig.",
        "The connection to the source is not secure.";
    SourceLocal =>
        "De bron wijst naar je eigen netwerk. Dat mag niet.",
        "The source points to your own network. That is not allowed.";
    SourceFailed => "De bron ophalen is mislukt.", "Fetching the source failed.";
    /// Followed by the status code the server answered with.
    SourceStatus => "De bron gaf een fout:", "The source returned an error:";
    SourceRedirect =>
        "De bron verwijst door naar een adres dat niet mag.",
        "The source redirects to an address that is not allowed.";
    SourceTooManyRedirects =>
        "De bron verwijst te vaak door.",
        "The source redirects too many times.";
    SourceNotJson =>
        "De bron stuurde geen geldige JSON.",
        "The source did not send valid JSON.";

    WidgetsFull =>
        "Er zijn te veel widgets. Verwijder er eerst een.",
        "There are too many widgets. Remove one first.";
    WidgetNotFound => "Deze widget bestaat niet.", "This widget does not exist.";
    WidgetNotSaved =>
        "De widget kon niet opgeslagen worden.",
        "The widget could not be saved.";
    WidgetNotRemoved =>
        "De widget kon niet verwijderd worden.",
        "The widget could not be removed.";
    WidgetBadFileName =>
        "De bestandsnaam is geen geldige id.",
        "The file name is not a valid id.";
    WidgetIdMismatch =>
        "De id komt niet overeen met de bestandsnaam.",
        "The id does not match the file name.";
    WidgetUnreadable =>
        "Het bestand kon niet gelezen worden.",
        "The file could not be read.";

    /// Beside the battery level while it is charging.
    BatteryCharging => "Laadt op", "Charging";
    /// Beside the battery level: on the charger, but not charging.
    BatteryPluggedIn => "Aangesloten", "Plugged in";
    /// Beside the battery level while the PC runs on its battery.
    BatteryOnBattery => "Op batterij", "On battery";
    /// Label before the time a battery still lasts.
    BatteryRemaining => "Resterend", "Remaining";
    /// Shown while Windows has battery saver on.
    BatterySaver => "Batterijbesparing aan", "Battery saver on";
    /// Shown instead of a level on a PC without a battery.
    BatteryNone => "Deze pc heeft geen batterij.", "This PC has no battery.";

    /// Name of the screen that is part of a laptop.
    ScreenBuiltIn => "Ingebouwd scherm", "Built-in screen";
    /// Name of a plugged-in monitor that does not say what it is called.
    ScreenExternal => "Extern scherm", "External screen";
    /// Shown instead of a slider for a screen that cannot be dimmed from
    /// the PC.
    BrightnessNotSupported =>
        "Dit scherm laat zijn helderheid niet door je pc regelen.",
        "This screen does not let your PC set its brightness.";
    /// The screen can be dimmed, but did not take the new brightness.
    BrightnessFailed =>
        "De helderheid kon niet aangepast worden.",
        "The brightness could not be changed.";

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
    /// In the menu of Explorer on a file: put it on the shelf.
    MenuKeep => "Vastmaken in Notch", "Keep in Notch";
    /// In the menu of Explorer on a file: turn it into another format.
    MenuConvert => "Omzetten met Notch", "Convert with Notch";
    /// In the menu of Explorer on a file: offer it to a phone.
    MenuToPhone => "Naar je telefoon met Notch", "Send to phone with Notch";
    /// The switch in the settings that puts those three in the menu.
    SettingExplorerMenu => "Notch in het menu van Verkenner", "Notch in the Explorer menu";
    /// Under that switch: where Windows 11 shows the entries.
    SettingExplorerMenuHint =>
        "In Windows 11 staat het onder Meer opties weergeven.",
        "On Windows 11 it sits under Show more options.";
    /// The menu of Explorer could not be read or changed. Followed by the
    /// error code of Windows.
    ExplorerMenuFailed =>
        "Het menu van Verkenner kon niet worden aangepast.",
        "The Explorer menu could not be changed.";
    /// The switch stays off: an entry under one of the app's names is not
    /// ours.
    ExplorerMenuNameTaken =>
        "Een ander programma gebruikt de namen van Notch al in het menu van Verkenner.",
        "Another program already uses the names of Notch in the Explorer menu.";
    /// The note of what the app added to the menu could not be read or
    /// written, so nothing in the menu was changed.
    ExplorerMenuNoRecord =>
        "Notch kon niet bijhouden wat het aan het menu toevoegt. Er is niets veranderd.",
        "Notch could not keep track of what it adds to the menu. Nothing was changed.";
    /// The app sits in a folder that a command in the menu cannot name.
    ExplorerMenuBadPlace =>
        "Notch staat in een map met een % in de naam. Zet het ergens anders en probeer opnieuw.",
        "Notch sits in a folder with a % in its name. Move it and try again.";

    /// Said by a helper that was given files while no panel is running.
    HandoverNoPanel => "Notch draait niet, start het eerst.",
        "Notch is not running, start it first.";
    /// The files went out, but the panel did not get them or did not say so.
    HandoverFailed => "Je bestanden zijn niet bij Notch aangekomen.",
        "Your files did not reach Notch.";
    /// The panel got the files and would not have them.
    HandoverRefused => "Notch nam je bestanden niet aan.",
        "Notch did not take your files.";
    HandoverNoFiles => "Geef minstens één bestand op.", "Name at least one file.";
    HandoverMissing => "Een van de bestanden bestaat niet.",
        "One of the files does not exist.";
    HandoverTooMany => "Dat zijn te veel bestanden in één keer.",
        "That is too many files at once.";
    HandoverTooLong => "De naam van een van de bestanden is te lang.",
        "The name of one of the files is too long.";
    /// A name that is not text cannot be passed on.
    HandoverBadName => "De naam van een van de bestanden is niet leesbaar.",
        "The name of one of the files cannot be read.";

    /// The PC has nothing to play sound on.
    SoundNoOutput => "Deze pc heeft niets om geluid op af te spelen.",
        "This PC has nothing to play sound on.";
    SoundNoMicrophone => "Er is geen microfoon gevonden.", "No microphone was found.";
    /// The volume or mute could not be read or changed. This and the two
    /// after it are followed by the code Windows gave.
    SoundFailed => "Het geluid aanpassen lukt niet.", "The sound could not be changed.";
    MicrophoneFailed => "De microfoon aanpassen lukt niet.",
        "The microphone could not be changed.";
    SoundSettingsFailed => "De geluidsinstellingen openen lukt niet.",
        "The sound settings could not be opened.";
    /// What other apps play cannot be followed. Followed by the code
    /// Windows gave.
    MediaUnavailable => "Notch kan niet zien wat er speelt.", "Notch cannot see what is playing.";
    /// An app did not do what the media buttons asked of it.
    MediaRefused => "Deze app reageert daar niet op.", "This app does not respond to that.";
    /// The waveform has nothing to listen to. Followed by the code Windows
    /// gave.
    WaveformFailed => "Notch kan het geluid niet volgen.", "Notch cannot follow the sound.";
    /// Followed by the code Windows gave.
    BatteryUnread => "De batterij aflezen lukt niet.", "The battery could not be read.";
    /// A file on a tile that was moved or deleted in the meantime.
    FileNotFound => "Dit bestand bestaat niet meer.", "This file no longer exists.";
    /// This and the next are followed by the code Windows gave.
    FileOpenFailed => "Dit bestand openen lukt niet.", "This file could not be opened.";
    LinkOpenFailed => "Deze link openen lukt niet.", "This link could not be opened.";
    /// Who uses the microphone and the camera cannot be told. Followed by
    /// the code Windows gave.
    CallsUnread => "Notch kan niet zien of je in gesprek bent.",
        "Notch cannot see whether you are in a call.";
    /// The window of a call that was closed in the meantime.
    WindowGone => "Dit venster is er niet meer.", "This window is no longer there.";
    WindowNotRaised => "Dit venster naar voren halen lukt niet.",
        "This window could not be brought to the front.";
    /// The files selected in Explorer. Followed by the code Windows gave.
    SelectionUnread => "De selectie in Verkenner lezen lukt niet.",
        "The selection in Explorer could not be read.";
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

    /// The home page while no app plays anything.
    MediaNothing => "Er speelt niets", "Nothing playing";
    MediaNothingHint => "Zet iets op.", "Put something on.";
    /// What a screen reader calls the zone with what plays.
    MediaNowPlaying => "Speelt nu", "Now playing";
    /// In place of the title of something that plays without saying what
    /// it is.
    MediaUntitled => "Zonder titel", "Untitled";
    /// What a screen reader calls the mark of the app that plays.
    MediaSource => "Speelt in", "Playing in";
    /// The buttons that steer what plays.
    MediaPrevious => "Vorige", "Previous";
    MediaPlay => "Afspelen", "Play";
    MediaPause => "Pauzeren", "Pause";
    MediaNext => "Volgende", "Next";

    /// The home page while there is no calendar at all.
    CalendarNone => "Geen agenda", "No calendar";
    CalendarNoneHint => "Voeg er een toe bij Instellingen.", "Add one in Settings.";
    /// The home page while the calendars are fetched for the first time.
    CalendarLoading => "Agenda laden", "Loading calendar";
    /// The home page when nothing is left in the calendar this week.
    CalendarNothingThisWeek => "Niets meer deze week", "Nothing else this week";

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
    /// What a screen reader calls the small notch.
    ReaderNotch => "Notch", "Notch";
    /// What a screen reader calls the open panel.
    ReaderPanel => "Notch-paneel", "Notch panel";
    /// The kind of control a screen reader names after a switch.
    ReaderSwitchKind => "schakelaar", "toggle switch";
    /// What a screen reader says for a control that a page left without a
    /// name. A page never should; silence would be worse.
    ReaderButton => "Knop", "Button";
    ReaderSwitch => "Schakelaar", "Switch";
    ReaderSlider => "Schuifregelaar", "Slider";
    ReaderTab => "Tabblad", "Tab";
    ReaderItem => "Item", "Item";
    ReaderField => "Tekstveld", "Text field";
    /// What a screen reader reads as the value of a field whose text is a
    /// secret, when there is something in it.
    ReaderFilledIn => "Ingevuld", "Filled in";
    ReaderPicture => "Beeld", "Picture";

    /// In place of the live picture of a window: Windows keeps none of a
    /// window that is minimised.
    LiveMinimized => "Dit venster is geminimaliseerd.", "This window is minimised.";
    /// Followed by the code Windows gave.
    LiveFailed => "Meekijken met dit venster lukt niet.", "This window cannot be shown live.";

    /// The media page. Buttons that steer what plays; the two after
    /// repeat say what it does now.
    MediaStop => "Stoppen", "Stop";
    MediaRewind => "Terugspoelen", "Rewind";
    MediaForward => "Vooruitspoelen", "Fast forward";
    MediaShuffle => "Willekeurig", "Shuffle";
    MediaRepeat => "Herhalen", "Repeat";
    MediaRepeatAll => "Herhaalt alles", "Repeating all";
    MediaRepeatOne => "Herhaalt dit nummer", "Repeating this track";
    MediaSpeed => "Snelheid", "Speed";
    /// What a screen reader calls the slider that moves through a track.
    MediaTimeline => "Tijdlijn", "Timeline";
    /// The list of apps that play something.
    MediaPlayers => "Spelers", "Players";
    /// The output, when Windows gives it no name, and its tooltip.
    MediaOutput => "Uitvoer", "Output";
    MediaChooseOutput => "Kies een uitvoer in Windows", "Choose an output in Windows";
    MediaVolume => "Volume", "Volume";
    MediaMute => "Dempen", "Mute";
    MediaUnmute => "Geluid aan", "Unmute";
    /// What a screen reader calls the live picture of a window. Followed
    /// by the title of what plays.
    LivePicture => "Live beeld", "Live picture";
    LiveCloser => "Inzoomen", "Zoom in";
    LiveFurther => "Uitzoomen", "Zoom out";
    /// Beside the live picture: Windows shows no protected video in it.
    LiveProtected => "Beveiligde video blijft zwart.", "Protected video stays black.";
    /// Button after something failed.
    TryAgain => "Opnieuw proberen", "Try again";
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
    /// The calls page while nobody is in a call.
    CallsNone => "Geen gesprek", "No call";
    CallsNoneHint => "Als je belt, staat het hier.", "Your call shows up here.";
    /// Above the sentence that says why Notch cannot tell.
    CallsUnknown => "Onbekend", "Unknown";
    /// What a screen reader calls the place of the window of the call.
    CallWindow => "Gespreksvenster", "Call window";
    /// The microphone and the camera, and how they stand.
    Microphone => "Microfoon", "Microphone";
    MicrophoneOn => "Aan", "On";
    MicrophoneMuted => "Gedempt", "Muted";
    MicrophoneNone => "Niet gevonden", "Not found";
    MicrophoneMute => "Microfoon dempen", "Mute microphone";
    MicrophoneUnmute => "Dempen opheffen", "Unmute microphone";
    CameraName => "Camera", "Camera";
    CameraOn => "Aan", "On";
    CameraOff => "Uit", "Off";
    /// The buttons of the camera mirror, and what its picture is called.
    MirrorOpen => "Spiegel", "Mirror";
    MirrorClose => "Spiegel sluiten", "Close mirror";
    MirrorPicture => "Beeld van je camera", "Your camera picture";
    /// Why the camera mirror shows nothing. The last is followed by the
    /// code Windows gave.
    CameraNotFound => "Geen camera gevonden.", "No camera found.";
    CameraDenied => "Camera staat uit in Windows.", "Camera is off in Windows.";
    CameraFailed => "De camera start niet.", "The camera does not start.";
    // The widgets page.
    WidgetsEmpty => "Nog geen widgets", "No widgets yet";
    WidgetsEmptyHint => "Kies er een, of laat je AI er een maken.",
        "Pick one, or have your AI make one.";
    WidgetsPick => "Widget kiezen", "Pick a widget";
    WidgetsLoading => "Widgets laden", "Loading widgets";
    WidgetsPrevious => "Vorige widgets", "Previous widgets";
    WidgetsNext => "Volgende widgets", "Next widgets";
    WidgetsAdd => "Widgets toevoegen of weghalen", "Add or remove widgets";
    WidgetsBack => "Terug", "Back";
    WidgetsAddThis => "Toevoegen", "Add";
    WidgetsRemoveThis => "Weghalen", "Remove";
    WidgetsCancel => "Annuleren", "Cancel";
    /// After a number: cards that do not fit.
    WidgetsMore => "niet getoond", "not shown";
    /// After how long ago a widget was last up to date: "2 u oud".
    WidgetsAgeOld => "oud", "old";
    WidgetsGalleryWeather => "Weer", "Weather";
    WidgetsGalleryWeatherNote => "Van open-meteo.com", "From open-meteo.com";
    WidgetsGalleryCountdown => "Aftellen", "Countdown";
    WidgetsGalleryCountdownNote => "Dagen tot een datum", "Days until a date";
    WidgetsGalleryChecklist => "Checklist", "Checklist";
    WidgetsGalleryChecklistNote => "Vink je dag af", "Tick off your day";
    WidgetsGalleryStars => "GitHub-sterren", "GitHub stars";
    WidgetsGalleryStarsNote => "Van api.github.com", "From api.github.com";
    WidgetsGalleryHealth => "Deze pc", "This PC";
    WidgetsGalleryHealthNote => "Processor en geheugen", "Processor and memory";
    WidgetsParamPlace => "Plaats", "Place";
    WidgetsParamLatitude => "Breedtegraad", "Latitude";
    WidgetsParamLongitude => "Lengtegraad", "Longitude";
    WidgetsParamOwner => "Eigenaar", "Owner";
    WidgetsParamRepo => "Repository", "Repository";
    WidgetsParamName => "Naam", "Name";
    WidgetsParamDate => "Datum (jjjj-mm-dd)", "Date (yyyy-mm-dd)";
    /// Before the name of the server a widget will ask.
    WidgetsAsks => "Notch haalt dan gegevens op bij", "Notch will then get data from";
    /// Over what is wrong with a file in the widget folder.
    WidgetsNotAWidget => "Dit bestand is geen widget.", "This file is not a widget.";
    /// On a card that waits for its server.
    WidgetsFetching => "Ophalen", "Fetching";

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

    /// Above the choices, and before the choice while it is being made.
    ConvertTitle => "Omzetten naar", "Convert to";
    /// Above the progress.
    ConvertBusy => "Bezig met omzetten", "Converting";
    ConvertLooking => "Bestanden bekijken", "Looking at the files";
    /// Beside the choices.
    ConvertKeepsOriginal => "Je origineel blijft staan.", "Your original stays as it is.";
    ConvertCancel => "Annuleren", "Cancel";
    /// The list of the files that were made.
    ConvertDone => "Klaar", "Done";
    /// Opens the folder with the files that were made.
    ConvertShowFolder => "Toon in map", "Show in folder";

    /// Beside the code on the PC.
    PhoneScan => "Scan met je telefoon", "Scan with your phone";
    PhoneSameWifi => "Je telefoon moet op hetzelfde wifi zitten.", "Your phone has to be on the same Wi-Fi.";
    /// The code itself, for a screen reader.
    PhoneCode => "QR-code voor je telefoon", "QR code for your phone";
    PhoneStarting => "Delen starten", "Starting to share";
    /// Sharing could not start. Under it stands why.
    PhoneFailed => "Delen lukt niet", "Sharing does not work";
    /// Sharing stopped because no phone came by.
    PhoneEnded => "Delen is gestopt", "Sharing has stopped";
    PhoneEndedHint => "Er was al even geen telefoon.", "There was no phone for a while.";
    PhoneAgain => "Opnieuw delen", "Share again";
    /// Button that stops sharing.
    PhoneStop => "Stoppen", "Stop";
    /// While no file went either way.
    PhoneNothingYet => "Nog niets ontvangen", "Nothing received yet";
    PhoneNothingYetHint => "Wat je telefoon stuurt, komt hier.", "What your phone sends shows up here.";
    /// A file the phone has downloaded, for a screen reader.
    PhoneFetched => "Opgehaald", "Downloaded";

    /// A conversion that did not work out, on the small notch and the home
    /// page.
    JobFailed => "Mislukt", "Failed";
    /// Button beside it: go to the tray, where the result is.
    JobShow => "Tonen", "Show";

    /// Files were dropped on Convert while others are being converted.
    ConvertStillBusy =>
        "Dit is nog bezig. Zet de andere bestanden daarna om.",
        "This is still going on. Convert the other files after it.";
    /// Folders were among the files for the phone.
    PhoneNoFolders =>
        "Mappen gaan niet mee, een ZIP ervan wel.",
        "Folders do not come along, a ZIP of them does.";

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
    AiNoSessions => "Geen sessies", "No sessions";
    AiNoSessionsHint => "Koppel hiernaast Claude of Codex.", "Link Claude or Codex beside this.";
    AiNothingYet => "Wat je tools doen, zie je hier.", "What your tools do shows up here.";
    AiSessions => "Sessies", "Sessions";
    AiWaiting => "Wacht op jou", "Waiting for you";
    AiWorking => "Bezig", "Working";
    AiDone => "Klaar", "Done";
    /// Elapsed time of less than a minute.
    AiJustNow => "net", "just now";
    /// Behind the name of a tool that has a question.
    AiAsks => "vraagt iets", "asks something";
    AiUnknownTool => "Een programma", "A program";
    AiQuestion => "Vraag", "Question";
    AiAnswers => "Antwoorden", "Answers";
    AiOverview => "Overzicht", "Overview";
    AiNoAnswer => "Niet antwoorden", "Do not answer";
    AiCloseNotice => "Melding sluiten", "Close notice";
    /// On the home page and the small notch: opens the question.
    AiLook => "Bekijk", "Look";
    AiLinks => "Koppelingen", "Links";
    AiLinkName => "Koppeling met", "Link to";
    AiStateOff => "Niet gekoppeld", "Not linked";
    AiStateOn => "Gekoppeld", "Linked";
    AiStateNoHooks => "Zonder sessiestatus", "No session states";
    AiStateNotFound => "Niet gevonden", "Not found";
    AiStateBusy => "Even geduld", "One moment";
    /// Above the list of what linking changes, followed by the tool.
    AiConfirmTitle => "Dit voegt Notch toe aan", "Notch adds this to";
    AiAddsServer => "De MCP-server van Notch", "The MCP server of Notch";
    AiAddsHooks => "Hooks die melden wat een sessie doet", "Hooks that report what a session does";
    AiAddsNotify =>
        "De MCP-server, en een melding na elke beurt als je die nog niet hebt",
        "The MCP server, and a signal after each turn unless you have one";
    AiBackupNote =>
        "Eerst komt er een kopie naast elk bestand. Ontkoppelen haalt precies dit weer weg.",
        "A copy is put beside each file first. Unlinking takes exactly this out again.";
    AiDoLink => "Koppelen", "Link";
    AiCancel => "Annuleren", "Cancel";
    AiLoading => "Laden", "Loading";
    /// The title of the settings window.
    PrefsTitle => "Instellingen", "Settings";
    PrefsGeneral => "Algemeen", "General";
    PrefsAppearance => "Weergave", "Appearance";
    PrefsPages => "Pagina's", "Pages";
    PrefsCalendar => "Agenda", "Calendar";
    PrefsNotifications => "Meldingen", "Notifications";
    PrefsFocus => "Focus", "Focus";
    PrefsAi => "AI", "AI";
    PrefsPrivacy => "Privacy", "Privacy";
    PrefsAbout => "Over", "About";

    PrefsLanguage => "Taal", "Language";
    PrefsLanguageNote => "Systeem volgt de taal van Windows.", "System follows the language of Windows.";
    PrefsLanguageSystem => "Systeem", "System";
    PrefsDutch => "Nederlands", "Dutch";
    PrefsEnglish => "Engels", "English";
    PrefsWindows => "Windows", "Windows";
    PrefsStartWithWindows => "Starten met Windows", "Start with Windows";
    PrefsStartWithWindowsNote => "Notch start als je inlogt.", "Notch starts when you sign in.";
    PrefsExplorerNote =>
        "Zet Vastmaken, Omzetten en Naar je telefoon in het rechtsklikmenu van bestanden.",
        "Adds Keep, Convert and Send to phone to the right-click menu of files.";
    PrefsShowing => "Tevoorschijn komen", "Showing";
    PrefsMode => "De notch", "The notch";
    PrefsModeNote =>
        "Verstopt: duw de muis tegen de bovenrand.",
        "Hidden: push the mouse against the top edge.";
    PrefsDownloads => "Klare downloads aanbieden", "Offer finished downloads";
    PrefsDownloadsNote =>
        "Openen, bewaren of omzetten. Uit: Notch volgt de map Downloads niet.",
        "Open, keep or convert. Off: Notch does not follow the Downloads folder.";
    PrefsAutoHide => "Verstopt", "Hidden";
    PrefsAlways => "Altijd zichtbaar", "Always visible";
    PrefsShortcuts => "Sneltoetsen", "Shortcuts";
    PrefsShortcutToggle => "Tonen en verbergen", "Show and hide";
    PrefsShortcutClipboard => "Klembord openen", "Open clipboard";
    PrefsRecording => "Druk op de toetsen", "Press the keys";
    PrefsRecordingNote => "Escape annuleert.", "Escape cancels.";
    PrefsRecord => "Wijzigen", "Change";
    PrefsReset => "Standaard", "Default";

    PrefsSurface => "Materiaal", "Material";
    PrefsSurfaceNote =>
        "Automatisch kiest glas waar deze pc het goed tekent.",
        "Automatic picks glass where this PC draws it well.";
    PrefsAutomatic => "Automatisch", "Automatic";
    PrefsSolid => "Effen", "Solid";
    PrefsNoGlassUnknown =>
        "Geen glas: Windows zegt niet genoeg over deze pc.",
        "No glass: Windows does not say enough about this PC.";
    PrefsNoGlassTransparency =>
        "Geen glas: transparantie-effecten staan uit in Windows.",
        "No glass: transparency effects are off in Windows.";
    PrefsNoGlassSaver =>
        "Geen glas: batterijbesparing staat aan.",
        "No glass: battery saver is on.";
    PrefsNoGlassContrast =>
        "Geen glas: je gebruikt een contrastthema.",
        "No glass: you use a contrast theme.";
    PrefsNoGlassRemote =>
        "Geen glas: je bedient deze pc op afstand.",
        "No glass: you use this PC remotely.";
    PrefsNoGlassOld =>
        "Geen glas: daarvoor is Windows 11 nodig.",
        "No glass: it needs Windows 11.";
    PrefsNoGlassFailed =>
        "Geen glas: Windows kon het niet tekenen.",
        "No glass: Windows could not draw it.";
    PrefsFollowsWindows =>
        "Beweging en tekstgrootte volgen de instellingen van Windows.",
        "Motion and text size follow the settings of Windows.";

    PrefsPagesNote =>
        "Sleep of gebruik de pijlen om de volgorde te veranderen. Eén pagina opent als eerste.",
        "Drag or use the arrows to change the order. One page opens first.";
    PrefsDrag => "Verslepen", "Drag";
    PrefsMoveUp => "Omhoog", "Move up";
    PrefsMoveDown => "Omlaag", "Move down";
    PrefsOpenFirst => "Als eerste openen", "Open first";
    PrefsOpensFirst => "Opent als eerste", "Opens first";
    PrefsShowPage => "Tonen", "Show";

    PrefsCalendarAdd => "Agenda toevoegen", "Add a calendar";
    PrefsCalendarAddNote =>
        "Plak de iCal-link van je agenda. Alleen https. De link wordt versleuteld bewaard en niet meer getoond.",
        "Paste the iCal link of your calendar. https only. The link is kept encrypted and never shown again.";
    PrefsLink => "Link", "Link";
    PrefsName => "Naam", "Name";
    PrefsNameHint => "Leeg: de naam uit de agenda", "Empty: the name in the calendar";
    PrefsColour => "Kleur", "Colour";
    PrefsAdd => "Toevoegen", "Add";
    PrefsYourCalendars => "Jouw agenda's", "Your calendars";
    PrefsNoCalendars => "Nog geen agenda's toegevoegd.", "No calendars added yet.";
    PrefsEdit => "Wijzigen", "Edit";
    PrefsSave => "Opslaan", "Save";
    PrefsRemove => "Verwijderen", "Remove";
    PrefsBadLink =>
        "Dit is geen https-link naar een agenda.",
        "This is not an https link to a calendar.";
    PrefsUnreachable => "Niet bijgewerkt", "Not up to date";
    PrefsUnnamed => "Naamloze agenda", "Unnamed calendar";

    PrefsHideContent => "Inhoud verbergen", "Hide content";
    PrefsHideContentNote =>
        "Toont alleen de app en het aantal meldingen.",
        "Shows only the app and the number of notifications.";
    PrefsMuted => "Gedempte apps", "Muted apps";
    PrefsNoMuted =>
        "Geen. Dempen doe je op de pagina Meldingen.",
        "None. You mute an app on the Notifications page.";
    PrefsUnmute => "Weer tonen", "Unmute";

    PrefsSessionLength => "Duur van een sessie", "Session length";
    PrefsMinutes => "min", "min";
    PrefsHold => "Meldingen vasthouden", "Hold notifications";
    PrefsHoldNote =>
        "Ze komen tevoorschijn als de sessie voorbij is.",
        "They show when the session is over.";
    PrefsDistracting => "Afleidende apps", "Distracting apps";
    PrefsDistractingNote =>
        "Staat zo'n app tijdens focus een minuut vooraan, dan krijg je een seintje.",
        "If one stays in front for a minute during focus, you get a nudge.";
    PrefsAppName => "Naam van het programma", "Program name";
    PrefsNoApps => "Geen afleidende apps.", "No distracting apps.";

    PrefsAiNote =>
        "Koppelen voegt Notch toe als MCP-server. Er komt eerst een kopie van het bestand en ontkoppelen haalt alleen weg wat Notch toevoegde.",
        "Linking adds Notch as an MCP server. The file is copied first, and unlinking removes only what Notch added.";
    PrefsChanges => "Wijzigt", "Changes";
    PrefsNotInstalled => "Niet gevonden op deze pc.", "Not found on this PC.";

    PrefsKept => "Wat Notch bewaart", "What Notch keeps";
    PrefsDataFolder => "Map", "Folder";
    PrefsKeptHere => "In die map", "In that folder";
    PrefsCopy => "Kopiëren", "Copy";
    PrefsKeptSettings => "Instellingen", "Settings";
    PrefsKeptNotes => "Notities, ook verwijderde", "Notes, deleted ones too";
    PrefsKeptEvents => "Eigen afspraken", "Your own events";
    PrefsKeptLinks => "Agendalinks, versleuteld", "Calendar links, encrypted";
    PrefsKeptWidgets => "Widgets", "Widgets";
    PrefsKeptAi => "Wat bij AI-programma's is toegevoegd", "What was added to AI programs";
    PrefsKeptMemory => "Alleen in het geheugen", "In memory only";
    PrefsKeptClipboard => "Klembordgeschiedenis en meldingen", "Clipboard history and notifications";
    PrefsClear => "Wissen", "Clear";
    PrefsClearClipboard => "Klembordgeschiedenis", "Clipboard history";
    PrefsClearClipboardNote =>
        "Vergeet alles wat Notch van het klembord bijhoudt.",
        "Forgets everything Notch keeps of the clipboard.";
    PrefsCounters => "Geleerde gewoontes", "Learned habits";
    PrefsCountersNote =>
        "Alleen namen van apps, pagina's en formaten. Blijft op deze pc. Na wissen komt ook terug wat je wegklikte.",
        "Only names of apps, pages and formats. Stays on this PC. Clearing also brings back what you waved away.";
    PrefsUses => "keer", "times";
    PrefsCountersRow => "Wat Notch telt", "What Notch counts";
    PrefsSure => "Zeker weten?", "Are you sure?";
    PrefsYesClear => "Ja, wissen", "Yes, clear";
    PrefsYesRemove => "Ja, verwijderen", "Yes, remove";
    PrefsCancel => "Annuleren", "Cancel";

    PrefsVersion => "Versie", "Version";
    PrefsLicence => "Licentie", "Licence";
    PrefsUpdates => "Updates", "Updates";
    PrefsNoUpdates => "Notch zoekt niet zelf naar updates.", "Notch does not check for updates.";
    PrefsThirdParty => "Van anderen", "From others";
    PrefsThirdWeather => "Weergegevens van Open-Meteo.com, CC BY 4.0.", "Weather data by Open-Meteo.com, CC BY 4.0.";
    PrefsThirdIcons =>
        "GitHub-teken uit Simple Icons (CC0). Het merk is van GitHub.",
        "GitHub mark from Simple Icons (CC0). The mark belongs to GitHub.";
    PrefsThirdRust => "De windows-crate van Microsoft, MIT of Apache 2.0.", "The windows crate by Microsoft, MIT or Apache 2.0.";

    FirstOpenTitle => "Zo open je Notch", "How to open Notch";
    FirstOpenNote =>
        "Duw de muis tegen het midden van de bovenrand, of gebruik de sneltoets.",
        "Push the mouse against the middle of the top edge, or use the shortcut.";
    FirstStartTitle => "Starten met Windows?", "Start with Windows?";
    FirstStartNote =>
        "Dan staat Notch klaar als je inlogt. Je kunt dit later aanpassen.",
        "Then Notch is ready when you sign in. You can change this later.";
    FirstPagesTitle => "Welke pagina's wil je?", "Which pages do you want?";
    FirstPagesNote => "Je kunt dit later aanpassen.", "You can change this later.";
    FirstSkip => "Overslaan", "Skip";
    FirstNext => "Volgende", "Next";
    FirstDone => "Klaar", "Done";
    FirstStep => "Stap", "Step";
}
