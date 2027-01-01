//! The accounts that keep calendars, and the sync with them.

macro_rules! calendar_accounts {
    ($left:tt $($gathered:tt)*) => {
        gather! { $left $($gathered)*
            /// The server of an account does not take the name and the password.
            AccountSignIn => "De server weigert je naam of app-wachtwoord.",
                "The server refuses your name or app password.";
            /// The user and the server both changed an event, or the server does
            /// not take a change. What the user wrote stays as an event of Notch.
            AccountChangeKept =>
                "De online agenda had een andere versie. De jouwe staat apart in je agenda.",
                "The online calendar had another version. Yours is kept as a separate event.";
            /// An event of an online calendar that Notch cannot change: it repeats,
            /// or the user may only look at the calendar.
            AccountReadOnly => "Pas deze afspraak aan in de app van je online agenda.",
                "Change this event in the app of your online calendar.";
            /// What was typed to add an account does not do.
            AccountBadServer => "Vul het adres van de server in, zoals cloud.voorbeeld.be.",
                "Enter the address of the server, such as cloud.example.com.";
            AccountBadUser => "Vul de naam in waarmee je je aanmeldt.",
                "Enter the name you sign in with.";
            AccountBadPassword => "Vul het app-wachtwoord in.",
                "Enter the app password.";
            AccountTwice => "Dit account staat er al.", "This account is already there.";
            AccountTooMany => "Er is geen plaats voor nog een account. Verwijder er eerst een.",
                "There is no room for another account. Remove one first.";

            /// The accounts in the settings.
            AccountsTitle => "Accounts", "Accounts";
            AccountAdd => "Account toevoegen", "Add an account";
            AccountAddNote =>
                "Met iCloud staat wat je hier toevoegt ook op je iPhone, en omgekeerd.",
                "With iCloud, what you add here is on your iPhone too, and the other way round.";
            AccountWho => "Waar staat je agenda?", "Where is your calendar?";
            AccountOther => "Andere (CalDAV)", "Other (CalDAV)";
            AccountServer => "Adres van de server", "Server address";
            AccountUser => "Naam om je aan te melden", "Name to sign in with";
            AccountAppleUser => "E-mailadres van je Apple-account", "Email of your Apple Account";
            AccountMailUser => "Je volledige e-mailadres", "Your full email address";
            AccountPassword => "App-wachtwoord", "App password";
            AccountConnect => "Verbinden", "Connect";
            AccountConnecting => "Verbinden\u{2026}", "Connecting\u{2026}";
            AccountSteps => "Maak eerst een app-wachtwoord", "First make an app password";
            AccountStepsIcloud =>
                "1. Meld je aan op account.apple.com.\n2. Open Inloggen en beveiliging, en dan App-specifieke wachtwoorden.\n3. Maak er een met de naam Notch en plak het hieronder.\nJe gewone wachtwoord werkt hier niet.",
                "1. Sign in at account.apple.com.\n2. Open Sign-In and Security, then App-Specific Passwords.\n3. Make one named Notch and paste it below.\nYour usual password does not work here.";
            AccountStepsFastmail =>
                "1. Open in Fastmail de instellingen, en dan Privacy & Security.\n2. Maak bij App passwords een nieuw wachtwoord voor agenda's (CalDAV).\n3. Plak het hieronder. Je gewone wachtwoord werkt hier niet.",
                "1. In Fastmail, open the settings, then Privacy & Security.\n2. Under App passwords, make a new password for calendars (CalDAV).\n3. Paste it below. Your usual password does not work here.";
            AccountStepsNextcloud =>
                "1. Open in Nextcloud je instellingen, en dan Beveiliging.\n2. Maak onderaan een nieuw app-wachtwoord met de naam Notch.\n3. Plak het hieronder, met de naam die erbij staat.",
                "1. In Nextcloud, open your settings, then Security.\n2. At the bottom, create a new app password named Notch.\n3. Paste it below, with the name shown next to it.";
            AccountStepsOther =>
                "Kijk in de hulp van je agendadienst naar het CalDAV-adres. Kan je er een app-wachtwoord maken, gebruik dan dat. Een server in je eigen netwerk werkt niet.",
                "Look up the CalDAV address in the help of your calendar service. If you can make an app password there, use that one. A server in your own network does not work.";
            AccountOpenApple => "Open account.apple.com", "Open account.apple.com";
            AccountOpenFastmail => "Open Fastmail", "Open Fastmail";
            AccountGoogle => "Google lees je via een link", "Google is read by link";
            AccountGoogleNote =>
                "Google laat andere apps niet toe met een wachtwoord. Lezen kan wel:\n1. Open op je computer de instellingen van je agenda in Google Agenda.\n2. Kopieer bij Agenda integreren het Geheim adres in iCal-indeling.\n3. Plak het hier bij Agenda via een link.",
                "Google does not let other apps in with a password. Reading does work:\n1. On your computer, open the settings of your calendar in Google Calendar.\n2. Under Integrate calendar, copy the Secret address in iCal format.\n3. Paste it here under Calendar by link.";
            AccountOpenGoogle => "Open Google Agenda", "Open Google Calendar";
            AccountMicrosoft => "Microsoft lees je via een link", "Microsoft is read by link";
            AccountMicrosoftNote =>
                "Aanmelden bij Microsoft kan Notch nog niet. Lezen kan wel:\n1. Open in Outlook op het web Instellingen, Agenda, Gedeelde agenda's.\n2. Publiceer je agenda en kopieer de ICS-link.\n3. Plak die hier bij Agenda via een link.\nIemand met die link kan je agenda zien. Op het werk kan dit uitstaan.",
                "Notch cannot sign in to Microsoft yet. Reading does work:\n1. In Outlook on the web, open Settings, Calendar, Shared calendars.\n2. Publish your calendar and copy the ICS link.\n3. Paste it here under Calendar by link.\nAnyone with that link can see your calendar. At work this may be turned off.";
            AccountOpenOutlook => "Open Outlook", "Open Outlook";
            AccountToLink => "Link plakken", "Paste a link";
            /// Nothing was found where the user said the calendars are.
            AccountNothingThere => "Op dit adres staat geen agenda. Kijk het adres na.",
                "There is no calendar at this address. Check the address.";
            AccountSyncing => "Bijwerken\u{2026}", "Updating\u{2026}";
            AccountSynced => "Bijgewerkt om {time}", "Updated at {time}";
            AccountSyncedOn => "Bijgewerkt op {day}", "Updated on {day}";
            AccountNotYet => "Nog niet bijgewerkt", "Not updated yet";
            AccountSyncNow => "Nu bijwerken", "Update now";
            AccountNewPassword => "Nieuw app-wachtwoord", "New app password";
            AccountRemoveNote =>
                "Het account gaat uit Notch. Op de server en op je andere toestellen blijft alles staan.",
                "The account leaves Notch. Everything stays on the server and on your other devices.";
            AccountLooksOnly => "Alleen lezen", "Read only";
            AccountNewEvents => "Nieuwe afspraken", "New events";
            AccountTarget => "Nieuwe afspraken komen in", "New events go to";
            /// Stands under the description of such an event.
            AccountKeptNote =>
                "Jouw versie: de online agenda heeft deze wijziging niet overgenomen.",
                "Your version: the online calendar did not take this change.";
        }
    };
}
