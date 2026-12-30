//! What was copied: the texts of an ordinary day and of a long one.

use super::super::Words;
use crate::clipboard::item::Kind;
use crate::strings::Lang;

/// A text that was copied, and what the history must take it for.
pub struct Clip {
    pub text: Words,
    pub kind: Kind,
    pub app: &'static str,
    pub minutes_ago: u64,
    pub pinned: bool,
}

const fn clip(text: Words, kind: Kind, app: &'static str, minutes_ago: u64) -> Clip {
    Clip {
        text,
        kind,
        app,
        minutes_ago,
        pinned: false,
    }
}

const fn pinned(text: Words, kind: Kind, app: &'static str, minutes_ago: u64) -> Clip {
    Clip {
        pinned: true,
        ..clip(text, kind, app, minutes_ago)
    }
}

const BROWSER: &str = "msedge.exe";
const EDITOR: &str = "Code.exe";
const CHAT: &str = "ms-teams.exe";
const MAIL: &str = "olk.exe";
const SHEET: &str = "EXCEL.EXE";
const WRITER: &str = "WINWORD.EXE";

/// What was copied on an ordinary day, the oldest first.
pub const TODAY: &[Clip] = &[
    pinned(
        Words::same("Voorbeeldlaan 12, 3511 AB Utrecht"),
        Kind::Address,
        BROWSER,
        180,
    ),
    pinned(Words::same("#1e90ff"), Kind::Colour, EDITOR, 150),
    clip(
        Words::new("morgen om 14u30", "tomorrow at 2pm"),
        Kind::DateTime,
        MAIL,
        64,
    ),
    clip(
        Words::same("fn total(prices: &[u32]) -> u32 {\n    prices.iter().sum()\n}"),
        Kind::Code,
        EDITOR,
        41,
    ),
    clip(
        Words::new("1250 * 1,21", "1250 * 1.21"),
        Kind::Calculation,
        SHEET,
        33,
    ),
    clip(
        Words::same("https://example.com/zeewind/planning"),
        Kind::Link,
        BROWSER,
        27,
    ),
    clip(
        Words::new(
            "Kun je de cijfers van kwartaal 3 nog even nalopen voor het overleg van elf uur?",
            "Could you go over the numbers of quarter 3 once more before the meeting at eleven?",
        ),
        Kind::Text,
        CHAT,
        9,
    ),
    clip(
        Words::new(
            "Dank je, ik kijk er vanmiddag naar.",
            "Thanks, I will look at it this afternoon.",
        ),
        Kind::Text,
        CHAT,
        2,
    ),
];

/// Texts that do not fit: a paragraph, a list, a long link, more code.
const LONG: &[(Words, &str)] = &[
    (
        Words::new(
            "Beste allemaal, hierbij de planning voor de oplevering van Zeewind. We \
             ronden deze week de testronde af, verwerken de laatste opmerkingen op \
             het instelscherm en leveren vrijdag op. Laat het vandaag nog weten als \
             je iets mist, dan nemen we het mee in het overleg van elf uur. Daarna \
             ligt de lijst vast en schuift alles wat nieuw is door naar Kompas.",
            "Hi all, here is the schedule for the delivery of Zeewind. This week we \
             finish the test round, work in the last comments on the settings \
             screen and deliver on Friday. Let us know today if you miss anything, \
             then we take it along to the meeting at eleven. After that the list is \
             fixed and everything new moves on to Kompas.",
        ),
        MAIL,
    ),
    (
        Words::new(
            "Agenda\n1. Planning\n2. Testronde\n3. Open punten\n4. Instelscherm\n\
             5. Vertalingen\n6. Toegankelijkheid\n7. Oplevering\n8. Rondvraag\n9. Afspraken",
            "Agenda\n1. Schedule\n2. Test round\n3. Open points\n4. Settings screen\n\
             5. Translations\n6. Accessibility\n7. Delivery\n8. Any other business\n9. Actions",
        ),
        WRITER,
    ),
    (
        Words::same(
            "https://example.com/zeewind/ontwerp/instelscherm\
             ?versie=12&weergave=compact&taal=nl&deel=sneltoetsen",
        ),
        BROWSER,
    ),
    (
        Words::same(
            "pub fn week_total(days: &[Day]) -> Minutes {\n    \
             let mut total = Minutes::ZERO;\n    \
             for day in days {\n        \
             if day.is_workday() {\n            \
             total += day.worked();\n        \
             }\n    \
             }\n    \
             total\n\
             }",
        ),
        EDITOR,
    ),
    (Words::same("sanne@example.com"), MAIL),
    (Words::same("rgb(30, 144, 255)"), EDITOR),
    (Words::same("(1250 + 480) * 4"), SHEET),
    (Words::new("12 november 2026", "12 November 2026"), MAIL),
    (
        Words::same("git switch -c instelscherm-sneltoetsen"),
        EDITOR,
    ),
    (
        Words::new(
            "Notulen staan in de map van Zeewind, onder Overleg.",
            "The minutes are in the Zeewind folder, under Meetings.",
        ),
        CHAT,
    ),
    (Words::same("zeewind-app/src/settings/shortcuts.rs"), EDITOR),
];

/// A checklist that was copied line by line: every check for every screen.
const CHECKS: [Words; 3] = [
    Words::new("Tekst nalopen:", "Go over the text:"),
    Words::new("Contrast controleren:", "Check the contrast:"),
    Words::new("Testen op een klein scherm:", "Test on a small screen:"),
];
const SCREENS: [Words; 6] = [
    Words::new("het inlogscherm", "the sign-in screen"),
    Words::new("de zoekbalk", "the search bar"),
    Words::new("het instelscherm", "the settings screen"),
    Words::new("de exportknop", "the export button"),
    Words::new("de weekstrook", "the week strip"),
    Words::new("het meldingenpaneel", "the notifications panel"),
];

/// When the long day started, in minutes before the moment, and how far
/// its items are apart.
const LONG_DAY_AGO: u64 = 300;
const MINUTES_APART: u64 = 3;

/// What a long day adds to the history, the oldest first: each text with
/// the app it came from and how many minutes ago it was copied.
pub(super) fn long_day(lang: Lang) -> Vec<(String, &'static str, u64)> {
    let checks = CHECKS.iter().flat_map(|check| {
        let line = move |screen: &Words| format!("{} {}", check.get(lang), screen.get(lang));
        SCREENS.iter().map(line)
    });
    let long = LONG
        .iter()
        .map(|(text, app)| (text.get(lang).to_owned(), *app));
    let all = checks.map(|text| (text, WRITER)).chain(long);
    all.enumerate()
        .map(|(index, (text, app))| {
            let ago = LONG_DAY_AGO.saturating_sub(index as u64 * MINUTES_APART);
            (text, app, ago)
        })
        .collect()
}
