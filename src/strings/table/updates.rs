//! Versions of Notch: what the settings, the gear and the tray menu say
//! about a newer one.

macro_rules! updates {
    ($left:tt $($gathered:tt)*) => {
        gather! { $left $($gathered)*
            UpdateTitle => "Updates", "Updates";
            UpdateNever =>
                "Er is nog niet gekeken of er een nieuwere versie is.",
                "Notch has not looked for a newer version yet.";
            UpdateLooking => "Kijken of er een nieuwere versie is\u{2026}", "Looking for a newer version\u{2026}";
            /// `{}` is when that was last looked at, as in "vandaag 14:05".
            UpdateCurrent =>
                "Je hebt de nieuwste versie. Laatst gekeken: {}.",
                "You have the newest version. Last looked: {}.";
            /// `{}` is the number of the version.
            UpdateNewer => "Versie {} is er", "Version {} is here";
            UpdateNoNotes =>
                "Er staat niet bij wat er nieuw is.",
                "It does not say what is new.";
            UpdateByHand =>
                "Notch kan deze versie niet zelf installeren, omdat de controlegegevens ontbreken.",
                "Notch cannot install this version by itself, because the details to check it are missing.";
            /// `{}` is how far it is, in percent.
            UpdateFetching => "Downloaden: {}%", "Downloading: {}%";
            UpdateRestarting =>
                "Notch start opnieuw met de nieuwe versie\u{2026}",
                "Notch is restarting with the new version\u{2026}";
            UpdateLook => "Nu kijken", "Look now";
            UpdateInstall => "Installeren en opnieuw starten", "Install and restart";
            UpdatePage => "Openen op GitHub", "Open on GitHub";
            UpdateAutomatic => "Zelf naar updates kijken", "Look for updates by itself";
            UpdateAutomaticNote =>
                "Hooguit een keer per dag, op GitHub. Installeren gebeurt alleen als jij op de knop drukt.",
                "Once a day at most, on GitHub. Nothing is installed until you press the button.";

            UpdateOffline =>
                "GitHub is niet bereikbaar. Probeer het later opnieuw.",
                "GitHub cannot be reached. Try again later.";
            UpdateNoRelease =>
                "Er is op GitHub geen versie van Notch te vinden.",
                "No version of Notch can be found on GitHub.";
            UpdateRefused =>
                "GitHub geeft nu geen antwoord. Probeer het later opnieuw.",
                "GitHub is not answering right now. Try again later.";
            UpdateStrange =>
                "GitHub geeft een antwoord dat niet klopt.",
                "GitHub gave an answer that makes no sense.";
            UpdateDamaged =>
                "Het bestand is niet het bestand dat GitHub beschrijft. Er is niets geïnstalleerd.",
                "The file is not the one GitHub describes. Nothing was installed.";
            UpdateNoAccess =>
                "Notch mag niet schrijven in de map waar het staat. Download de nieuwe versie zelf.",
                "Notch may not write in the folder it is in. Download the new version yourself.";
            UpdateDisk =>
                "De nieuwe versie kan niet worden opgeslagen. Is de schijf vol?",
                "The new version cannot be saved. Is the disk full?";
            UpdateNotPlaced =>
                "De nieuwe versie kan niet op zijn plek gezet worden. Notch is niet veranderd.",
                "The new version cannot be put in place. Notch has not changed.";
            /// `{}` is the number of the version.
            UpdateFellBack =>
                "Versie {} startte niet. Je vorige versie is terug.",
                "Version {} did not start. Your previous version is back.";
            UpdateMisplaced =>
                "De nieuwe versie startte niet, en notch.exe staat niet meer op zijn plek. Download Notch opnieuw.",
                "The new version did not start, and notch.exe is no longer in its place. Download Notch again.";

            /// The entry of the tray menu, and what the dot on the gear says.
            UpdateMark => "Nieuwe versie\u{2026}", "New version\u{2026}";
            UpdateMarkGear => "Instellingen, nieuwe versie", "Settings, new version";
            /// Behind "Laatst gekeken", in front of a time.
            UpdateToday => "vandaag", "today";
        }
    };
}
