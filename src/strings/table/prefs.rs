//! The settings window and the first start.

macro_rules! prefs {
    ($left:tt $($gathered:tt)*) => {
        gather! { $left $($gathered)*
            /// The title of the settings window.
            PrefsTitle => "Instellingen", "Settings";
            /// The buttons of its title bar, named as Windows names them.
            BarMinimize => "Minimaliseren", "Minimize";
            BarMaximize => "Maximaliseren", "Maximize";
            BarRestore => "Vorig formaat", "Restore";
            BarClose => "Sluiten", "Close";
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
            PrefsShortcutNone => "Geen", "None";
            /// Under the shortcut for the clipboard while its page is off.
            PrefsShortcutPageOff =>
                "De klembordpagina staat uit: de toets doet nu niets.",
                "The clipboard page is off: the keys do nothing now.";
            /// The button that records a shortcut, while there is none.
            PrefsShortcutChoose => "Kiezen", "Choose";

            PrefsBubble => "Bolletje achter de knoppen", "Bubble behind the buttons";
            PrefsBubbleNote =>
                "Glijdt mee met je muis over de pagina's.",
                "Follows your mouse along the pages.";
            PrefsWhite => "Zwart-wit", "Black and white";
            PrefsBlue => "Blauw", "Blue";
            PrefsGreen => "Groen", "Green";
            PrefsOrange => "Oranje", "Orange";
            PrefsPurple => "Paars", "Purple";
            PrefsPink => "Roze", "Pink";
            PrefsGlass => "Glas", "Glass";
            PrefsColours => "Kleuren", "Colours";
            PrefsColoursNote =>
                "Voor de notch, het paneel en dit venster. Automatisch volgt Windows.",
                "For the notch, the panel and this window. Automatic follows Windows.";
            PrefsLight => "Licht", "Light";
            PrefsDark => "Donker", "Dark";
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
                "Beweging, tekstgrootte en contrast volgen Windows.",
                "Motion, text size and contrast follow Windows.";

            PrefsPagesNote =>
                "Sleep of gebruik de pijlen om de volgorde te veranderen.",
                "Drag or use the arrows to change the order.";
            PrefsDrag => "Verslepen", "Drag";
            PrefsMoveUp => "Omhoog", "Move up";
            PrefsMoveDown => "Omlaag", "Move down";
            PrefsOpenFirst => "Als eerste openen", "Open first";
            PrefsOpensFirst => "Opent als eerste", "Opens first";
            PrefsShowPage => "Tonen", "Show";
            PrefsRemember => "Verdergaan waar je was", "Pick up where you left off";
            PrefsRememberNote =>
                "Opent op de laatste pagina. Is die er niet, dan op de eerste.",
                "Opens on the last page. If that is not there, on the first.";
            PrefsOnlyUseful => "Alleen tonen wat er is", "Only show what has something in it";
            PrefsOnlyUsefulNote =>
                "Een pagina zonder inhoud staat niet in de rij.",
                "A page with nothing in it is left out of the row.";
            PrefsWaitsMedia => "Verschijnt als er iets speelt", "Shows while something plays";
            PrefsWaitsTray =>
                "Verschijnt als je er bestanden heen sleept",
                "Shows once you drag files to it";
            PrefsWaitsClipboard => "Verschijnt zodra je iets kopieert", "Shows once you copy something";
            PrefsWaitsCalls => "Verschijnt tijdens een gesprek", "Shows during a call";
            PrefsWaitsNotifications =>
                "Verschijnt als er meldingen zijn",
                "Shows when there are notifications";
            PrefsWaitsAi => "Verschijnt als een AI-tool gekoppeld is", "Shows once an AI tool is linked";
            PrefsWaitsWidgets => "Verschijnt als je een widget hebt", "Shows once you have a widget";
            /// Button that opens the panel on a page that is not in the row.
            PrefsShowNow => "Nu openen", "Open now";

            PrefsCalendarAdd => "Agenda via een link", "Calendar by link";
            PrefsCalendarAddNote =>
                "Plak de iCal-link van je agenda. Alleen https. De link wordt versleuteld bewaard en niet meer getoond.",
                "Paste the iCal link of your calendar. https only. The link is kept encrypted and never shown again.";
            PrefsLink => "Link", "Link";
            PrefsName => "Naam", "Name";
            PrefsNameHint => "Leeg: de naam uit de agenda", "Empty: the name in the calendar";
            PrefsColour => "Kleur", "Colour";
            PrefsAdd => "Toevoegen", "Add";
            PrefsYourCalendars => "Toegevoegd via een link", "Added by link";
            PrefsReminders => "Herinneringen", "Reminders";
            PrefsRemindersNote =>
                "Vlak voor een afspraak zie je een herinnering op de kleine notch.",
                "Shortly before an event a reminder shows on the small notch.";
            PrefsRemindersPageOff =>
                "De pagina Agenda staat uit: er komen geen herinneringen.",
                "The Calendar page is off: there are no reminders.";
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
            /// Said of holding and of muting.
            PrefsOnlyInNotch =>
                "Dit geldt alleen in Notch: Windows toont zelf nog pop-ups.",
                "This only counts in Notch: Windows still shows its own pop-ups.";
            PrefsHoldPageOff =>
                "De pagina Meldingen staat uit.", "The Notifications page is off.";
            PrefsHoldNoAccess =>
                "Notch mag je meldingen niet lezen. Geef toegang via de pagina Meldingen.",
                "Notch may not read your notifications. Allow it on the Notifications page.";
            PrefsDistracting => "Afleidende apps", "Distracting apps";
            PrefsDistractingNote =>
                "Staat zo'n app tijdens focus een minuut vooraan, dan krijg je een seintje.",
                "If one stays in front for a minute during focus, you get a nudge.";
            PrefsAppName => "Naam van het programma", "Program name";
            PrefsNoApps => "Geen afleidende apps.", "No distracting apps.";

            PrefsAiNote =>
                "Koppelen voegt Notch toe als MCP-server op deze pc. Er komt eerst een kopie van het bestand en ontkoppelen haalt alleen weg wat Notch toevoegde.",
                "Linking adds Notch as an MCP server on this PC. The file is copied first, and unlinking removes only what Notch added.";
            PrefsChanges => "Wijzigt", "Changes";
            PrefsNotInstalled => "Niet gevonden op deze pc.", "Not found on this PC.";

            /// A linked tool, while the address it talks to is switched off.
            PrefsToolCutOff =>
                "Kan Notch niet bereiken. Zet hieronder de verbinding aan.",
                "Cannot reach Notch. Turn on the connection below.";
            /// A linked tool that has an address or a key of before.
            PrefsToolOldKey =>
                "Kent nog het vorige adres of de vorige sleutel.",
                "Still has the previous address or key.";
            /// A linked tool that starts a program of Notch instead.
            PrefsToolProgram =>
                "Werkt nog via een hulpprogramma. Koppel opnieuw om het adres te gebruiken.",
                "Still works through a helper program. Link again to use the address.";
            PrefsToolRelink => "Opnieuw koppelen", "Link again";
            /// The card about the address AI tools talk to.
            PrefsConnection => "Verbinding", "Connection";
            PrefsConnect => "AI-tools laten verbinden", "Let AI tools connect";
            PrefsConnectNote =>
                "Notch luistert dan op een adres dat alleen deze pc bereikt, en laat alleen tools met de sleutel binnen.",
                "Notch then listens at an address only this PC can reach, and only lets in tools that have the key.";
            PrefsAddress => "Adres", "Address";
            PrefsOtherTools => "Andere tools", "Other tools";
            PrefsOtherToolsNote =>
                "De opdracht is voor Claude Code, de JSON voor de meeste andere tools. De sleutel zit erin: deel ze met niemand.",
                "The command is for Claude Code, the JSON for most other tools. The key is in them: share them with nobody.";
            PrefsCopyCommand => "Opdracht kopiëren", "Copy command";
            PrefsCopyJson => "JSON kopiëren", "Copy JSON";
            PrefsKey => "Sleutel", "Key";
            PrefsKeyNote =>
                "Kent iemand anders de sleutel? Maak dan een nieuwe.",
                "Does someone else know the key? Then make a new one.";
            PrefsNewKey => "Nieuwe sleutel", "New key";
            PrefsKeySure =>
                "Elke gekoppelde tool moet je daarna opnieuw koppelen.",
                "You have to link every linked tool again after this.";
            PrefsYesRenew => "Ja, vernieuwen", "Yes, renew";

            PrefsKept => "Wat Notch bewaart", "What Notch keeps";
            PrefsDataFolder => "Map", "Folder";
            PrefsKeptHere => "In die map", "In that folder";
            PrefsCopy => "Kopiëren", "Copy";
            PrefsKeptSettings => "Instellingen", "Settings";
            PrefsKeptNotes => "Notities, ook verwijderde", "Notes, deleted ones too";
            PrefsKeptEvents => "Eigen afspraken en taken", "Your own events and to-dos";
            PrefsKeptLinks => "Agendalinks, versleuteld", "Calendar links, encrypted";
            PrefsKeptAccounts =>
                "Agenda-accounts: server, naam en agenda's, het app-wachtwoord versleuteld",
                "Calendar accounts: server, name and calendars, the app password encrypted";
            PrefsKeptCopies =>
                "Een kopie van je agenda's uit links en accounts, niet versleuteld",
                "A copy of your calendars from links and accounts, not encrypted";
            PrefsKeptUnsent =>
                "Agendawijzigingen die nog verstuurd moeten worden, niet versleuteld",
                "Calendar changes still to be sent, not encrypted";
            PrefsKeptUpdates =>
                "Wanneer Notch naar een nieuwere versie keek, en wat er was",
                "When Notch looked for a newer version, and what it found";
            PrefsKeptShelf =>
                "De lijst van de pagina Bestanden, geen kopie\u{eb}n",
                "The list on the Files page, not copies";
            PrefsKeptWidgets => "Widgets", "Widgets";
            PrefsKeptAi => "Wat bij AI-programma's is toegevoegd", "What was added to AI programs";
            PrefsKeptKey => "De sleutel voor AI-tools, versleuteld", "The key for AI tools, encrypted";
            PrefsKeptMemory => "Alleen in het geheugen", "In memory only";
            PrefsKeptClipboard =>
                "Klembordgeschiedenis, meldingen en mail",
                "Clipboard history, notifications and mail";
            PrefsClear => "Wissen", "Clear";
            PrefsClipboardKeep => "Klembord onthouden", "Remember the clipboard";
            PrefsClipboardKeepNote =>
                "Uit is pauzeren, zoals met de knop op de klembordpagina: er komt niets nieuws bij, ook na een herstart.",
                "Off is pausing, as the button on the clipboard page does: nothing new is kept, also after a restart.";
            PrefsClipboardPageOff =>
                "De klembordpagina staat uit: er wordt niets bewaard.",
                "The clipboard page is off: nothing is kept.";
            PrefsClearClipboard => "Klembordgeschiedenis", "Clipboard history";
            PrefsClearClipboardNote =>
                "Vergeet alles wat Notch van het klembord bijhoudt, ook wat je hebt vastgezet.",
                "Forgets everything Notch keeps of the clipboard, pinned items too.";
            /// In the question before it, followed by how many are pinned.
            PrefsSurePinned =>
                "Ook weg, je vastgezette items:", "Your pinned items go too:";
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
            /// The same while the shortcut to show and hide is switched off.
            FirstOpenNoteNoKeys =>
                "Duw de muis tegen het midden van de bovenrand.",
                "Push the mouse against the middle of the top edge.";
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
    };
}
