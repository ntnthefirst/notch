//! The AI tools: linking them and what they report.

macro_rules! ai {
    ($left:tt $($gathered:tt)*) => {
        gather! { $left $($gathered)*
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
            /// The address tools are linked to cannot be opened.
            AiNoPort =>
                "Notch vond geen vrije poort op deze pc. Probeer het nog eens.",
                "Notch found no free port on this PC. Try again.";
            /// After the user asked for a new key.
            AiNewKey =>
                "Nieuwe sleutel gemaakt. Koppel je tools opnieuw.",
                "New key made. Link your tools again.";
            /// The thread that links is gone.
            AiLinksGone => "Koppelen lukt nu niet. Start Notch opnieuw.",
                "Linking does not work right now. Restart Notch.";
            /// Notch's own record of what it added cannot be read or written.
            AiLinkNoRecord =>
                "Notch kan zijn eigen gegevens niet lezen of opslaan.",
                "Notch cannot read or save its own data.";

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
            /// Linked, but to an address or with a key that changed since.
            AiStateStale => "Koppel opnieuw", "Link again";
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
        }
    };
}
