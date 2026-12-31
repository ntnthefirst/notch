//! Sending files to and from a phone.

macro_rules! phone {
    ($left:tt $($gathered:tt)*) => {
        gather! { $left $($gathered)*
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

            /// Folders were among the files for the phone.
            PhoneNoFolders =>
                "Mappen gaan niet mee, een ZIP ervan wel.",
                "Folders do not come along, a ZIP of them does.";
        }
    };
}
