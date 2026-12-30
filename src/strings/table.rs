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
}
