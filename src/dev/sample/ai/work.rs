//! What the tools are doing, in which folder, and what they ask.

use super::super::Words;
use crate::ai::Tool;
use crate::ai::hub::State as Stage;

/// A question with the answers to choose from.
pub(super) struct Question {
    pub text: Words,
    pub options: Vec<Words>,
}

/// One tool at work.
pub(super) struct Work {
    pub tool: Tool,
    /// The folder it works in, which is the name of the project.
    pub folder: &'static str,
    pub stage: Stage,
    /// What it says it is doing.
    pub message: Words,
    /// How long ago it started on that, in minutes.
    pub minutes_ago: u64,
    pub question: Option<Question>,
    /// The title and the text of a notice it sent.
    pub notice: Option<(Words, Words)>,
}

fn work(tool: Tool, folder: &'static str, stage: Stage, message: Words, minutes_ago: u64) -> Work {
    Work {
        tool,
        folder,
        stage,
        message,
        minutes_ago,
        question: None,
        notice: None,
    }
}

/// An ordinary morning: one tool runs tests, one is done, one asks.
pub(super) fn today() -> [Work; 3] {
    let running = Words::new(
        "Tests draaien voor het instelscherm",
        "Running the tests for the settings screen",
    );
    let done = Words::new(
        "Contrast van de exportknop aangepast",
        "Adjusted the contrast of the export button",
    );
    let asking = Words::new("Wacht op je antwoord", "Waiting for your answer");
    let migrations = Question {
        text: Words::new(
            "De oude migraties worden niet meer gebruikt. Mag ik ze verwijderen?",
            "The old migrations are no longer used. May I delete them?",
        ),
        options: vec![
            Words::new("Ja, verwijder ze", "Yes, delete them"),
            Words::new("Nee, laat ze staan", "No, keep them"),
            Words::new("Maak eerst een kopie", "Make a copy first"),
        ],
    };
    let passed = (
        Words::new("Klaar", "Done"),
        Words::new(
            "214 tests geslaagd in kompas-site.",
            "214 tests passed in kompas-site.",
        ),
    );
    [
        work(Tool::ClaudeCode, "zeewind-app", Stage::Working, running, 3),
        Work {
            notice: Some(passed),
            ..work(Tool::Codex, "kompas-site", Stage::Done, done, 12)
        },
        Work {
            question: Some(migrations),
            ..work(Tool::ClaudeCode, "notities-cli", Stage::Waiting, asking, 1)
        },
    ]
}

/// The folders of a day on which everything runs at once.
const MORE_FOLDERS: [&str; 9] = [
    "zeewind-docs",
    "kompas-api",
    "huisstijl",
    "weekstrook-proef",
    "export-tool",
    "vertalingen",
    "testdata",
    "website-kraanvogel",
    "archief-2025",
];
const STAGES: [Stage; 3] = [Stage::Working, Stage::Done, Stage::Waiting];
const TOOLS: [Tool; 3] = [Tool::ClaudeCode, Tool::Codex, Tool::ClaudeDesktop];
const MESSAGES: [Words; 3] = [
    Words::new(
        "Alle teksten van het instelscherm nalopen, de vertalingen bijwerken waar de \
         Nederlandse tekst is veranderd, en daarna de tests voor beide talen opnieuw \
         draaien om te zien of er nog ergens een tekst wordt afgebroken",
        "Going over all texts of the settings screen, updating the translations where \
         the Dutch text has changed, and then running the tests for both languages \
         again to see whether a text is still cut off somewhere",
    ),
    Words::new("Export naar PDF gerepareerd", "Fixed the export to PDF"),
    Words::new("Wacht op je antwoord", "Waiting for your answer"),
];
/// A question with as many answers as a question can have.
const APPROACHES: [Words; 6] = [
    Words::new("Alleen de exportknop", "Only the export button"),
    Words::new("Alle knoppen op dit scherm", "All buttons on this screen"),
    Words::new("Alle knoppen in de app", "All buttons in the app"),
    Words::new(
        "Alleen de kleuren, niet de maten",
        "Only the colours, not the sizes",
    ),
    Words::new("Eerst een voorstel laten zien", "Show a proposal first"),
    Words::new("Niets doen", "Do nothing"),
];
/// How far apart the tools started, in minutes.
const MINUTES_APART: u64 = 3;

/// The work of a day on which twelve sessions are open: the ordinary
/// three, and nine more that take turns working, finishing and asking.
pub(super) fn everything() -> Vec<Work> {
    let mut all: Vec<Work> = today().into_iter().collect();
    for (index, folder) in MORE_FOLDERS.iter().enumerate() {
        let turn = index % STAGES.len();
        let minutes_ago = 2 + index as u64 * MINUTES_APART;
        let mut more = work(
            TOOLS[turn],
            folder,
            STAGES[turn],
            MESSAGES[turn],
            minutes_ago,
        );
        if STAGES[turn] == Stage::Waiting {
            more.question = Some(Question {
                text: Words::new(
                    "Het contrast van de exportknop is te laag. Ik kan alleen deze knop \
                     aanpassen, of meteen alle knoppen nalopen die dezelfde kleur gebruiken. \
                     Wat heeft je voorkeur?",
                    "The contrast of the export button is too low. I can change only this \
                     button, or go over all buttons that use the same colour right away. \
                     What do you prefer?",
                ),
                options: APPROACHES.to_vec(),
            });
        }
        if STAGES[turn] == Stage::Done {
            let title = Words::new("Klaar", "Done");
            more.notice = Some((title, MESSAGES[turn]));
        }
        all.push(more);
    }
    all
}
