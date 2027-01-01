//! The mail page, and the accounts behind it in the settings window.

macro_rules! mail {
    ($left:tt $($gathered:tt)*) => {
        gather! { $left $($gathered)*
            PageMail => "Mail", "Mail";
            MailUnreachable =>
                "De mailserver is niet bereikbaar.",
                "The mail server cannot be reached.";
            MailInsecure =>
                "De verbinding is niet veilig, dus je wachtwoord is niet verstuurd.",
                "The connection is not secure, so your password was not sent.";
            MailRefused =>
                "De server neemt dit adres en wachtwoord niet aan.",
                "The server does not accept this address and password.";
            MailBusy =>
                "De mailserver heeft het te druk.",
                "The mail server is busy.";
            MailOdd =>
                "De mailserver geeft een antwoord dat niet klopt.",
                "The mail server gave an answer that makes no sense.";
            MailLocked =>
                "Het wachtwoord kan op deze pc niet geopend worden. Voeg het account opnieuw toe.",
                "The password cannot be opened on this PC. Add the account again.";
            MailLoading => "Mail ophalen", "Getting mail";
            MailEmpty => "Je inbox is leeg", "Your inbox is empty";
            MailList => "Berichten", "Messages";
            /// Stands for a sender, subject or text that is not there.
            MailNoSubject => "Geen onderwerp", "No subject";
            MailNoSender => "Onbekende afzender", "Unknown sender";
            MailNoText =>
                "In dit bericht staat geen tekst.",
                "There is no text in this message.";
            MailGone =>
                "Dit bericht staat niet meer in je inbox.",
                "This message is no longer in your inbox.";
            /// Follows a number, as in "3 ongelezen".
            MailUnread => "ongelezen", "unread";
            MailNoneUnread => "Alles gelezen", "All read";
            MailChoose => "Kies een bericht om het te lezen.", "Choose a message to read it.";
            MailUnreadDot => "Ongelezen", "Unread";
            MailMarkRead => "Markeren als gelezen", "Mark as read";
            MailOpenWeb => "Openen in de browser", "Open in the browser";
            MailAgain => "Opnieuw proberen", "Try again";
            MailCut =>
                "Dit is het begin van een lang bericht.",
                "This is the start of a long message.";
            /// Followed by the names of files.
            MailFiles => "Bijlagen, te openen in je mailprogramma:", "Attachments, to open in your mail app:";
            MailNow => "nu", "now";
            MailMinutes => "min", "min";

            MailBadAddress => "Vul je hele mailadres in.", "Enter your whole email address.";
            MailBadServer =>
                "Vul de naam van de mailserver in, zoals imap.voorbeeld.nl.",
                "Enter the name of the mail server, such as imap.example.com.";
            MailBadPassword => "Vul het wachtwoord in.", "Enter the password.";
            MailMicrosoft =>
                "Outlook.com en Microsoft 365 nemen geen wachtwoord van andere apps meer aan. Je moet inloggen via Microsoft zelf, en dat kan Notch nog niet.",
                "Outlook.com and Microsoft 365 no longer accept a password from other apps. You have to sign in through Microsoft itself, and Notch cannot do that yet.";
            MailTooMany => "Meer accounts kunnen er niet bij.", "No more accounts can be added.";
            MailNotKept =>
                "Het account kon niet bewaard worden.",
                "The account could not be saved.";

            PrefsMailAdd => "Account toevoegen", "Add an account";
            PrefsMailProvider => "Waar zit je mail?", "Where is your mail?";
            PrefsMailGmail => "Gmail", "Gmail";
            PrefsMailApple => "iCloud", "iCloud";
            PrefsMailFastmail => "Fastmail", "Fastmail";
            PrefsMailMicrosoft => "Outlook", "Outlook";
            PrefsMailOther => "Anders", "Other";
            PrefsMailGmailSteps =>
                "Gmail wil een apart wachtwoord voor deze app. Dat kan alleen met verificatie in twee stappen. Maak het op de pagina van Google en plak het hieronder.",
                "Gmail needs a separate password for this app. That only works with 2-Step Verification. Make one on the Google page and paste it below.";
            PrefsMailAppleSteps =>
                "iCloud wil een app-specifiek wachtwoord. Maak het bij je Apple Account, onder Inloggen en beveiliging, en plak het hieronder.",
                "iCloud needs an app-specific password. Make one in your Apple Account, under Sign-In and Security, and paste it below.";
            PrefsMailFastmailSteps =>
                "Fastmail wil een app-wachtwoord. Maak het onder Privacy & Security en plak het hieronder. Met het Basic-abonnement kan dit niet.",
                "Fastmail needs an app password. Make one under Privacy & Security and paste it below. The Basic plan does not allow this.";
            PrefsMailOtherSteps =>
                "Je provider heeft een pagina met de naam van de IMAP-server. De verbinding is altijd versleuteld, over poort 993.",
                "Your provider has a page with the name of its IMAP server. The connection is always encrypted, over port 993.";
            PrefsMailSteps => "Eerst een wachtwoord voor deze app", "First, a password for this app";
            PrefsMailDetails => "Jouw gegevens", "Your details";
            PrefsMailOpenPage => "Pagina openen", "Open page";
            PrefsMailAddress => "Mailadres", "Email address";
            PrefsMailAddressHint => "naam@voorbeeld.nl", "name@example.com";
            PrefsMailServer => "Mailserver", "Mail server";
            PrefsMailServerHint => "imap.voorbeeld.nl", "imap.example.com";
            PrefsMailPassword => "Wachtwoord", "Password";
            PrefsMailConnect => "Verbinden", "Connect";
            PrefsMailYours => "Jouw accounts", "Your accounts";
            PrefsMailNone => "Nog geen mailaccounts.", "No mail accounts yet.";
            PrefsMailConnected => "Verbonden", "Connected";
            PrefsMailConnecting => "Verbinden met de server", "Connecting to the server";
            PrefsMailResting =>
                "Maakt verbinding als je de mailpagina opent",
                "Connects when you open the mail page";
            PrefsMailRemoveSure =>
                "Notch vergeet dit account en het wachtwoord. Je mail zelf blijft staan.",
                "Notch forgets this account and its password. Your mail itself stays.";
            PrefsMailBackground => "Ook op de achtergrond kijken", "Also check in the background";
            PrefsMailBackgroundNote =>
                "Houdt de verbinding open, zodat het aantal ongelezen berichten klopt als je Notch opent. Je krijgt geen meldingen. Staat stil bij energiebesparing.",
                "Keeps the connection open, so the number of unread messages is right when you open Notch. You get no notifications. Pauses while battery saver is on.";
            PrefsMailPrivate =>
                "AI-programma's kunnen je mail niet zien. Berichten staan alleen in het geheugen en worden niet op je pc bewaard. Je wachtwoord is versleuteld.",
                "AI programs cannot see your mail. Messages are in memory only and are not kept on your PC. Your password is encrypted.";
            PrefsWaitsMail =>
                "Verschijnt als je een mailaccount hebt",
                "Shows once you have a mail account";
            PrefsKeptMail =>
                "Mailaccounts, met versleuteld wachtwoord",
                "Mail accounts, with an encrypted password";
        }
    };
}
