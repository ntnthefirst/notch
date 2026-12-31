//! Starting the app, its settings file, shortcuts and place in Windows.

macro_rules! app {
    ($left:tt $($gathered:tt)*) => {
        gather! { $left $($gathered)*
            /// Followed by the option that was not understood.
            UnknownOption => "Onbekende optie", "Unknown option";
            /// Followed by the option that came without its value.
            MissingValue => "Deze optie mist een waarde", "This option needs a value";
            /// Shown when the app cannot start at all.
            StartFailed => "Notch kon niet starten.", "Notch could not start.";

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

            /// Shown after a click on a notification whose app Windows does not
            /// list.
            AppNotFound => "Windows vindt deze app niet.", "Windows cannot find this app.";
            /// Shown after a click on a notification whose app did not start.
            /// Followed by the code Windows gave.
            AppOpenFailed => "Deze app openen lukt niet.", "This app could not be opened.";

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
        }
    };
}
