//! What is written in the notes.

use super::super::Words;

pub(super) struct Written {
    pub text: Words,
    /// How long ago it was made, in minutes.
    pub made_ago: u64,
    pub pinned: bool,
    /// Whether this is the note the page has open.
    pub open: bool,
}

const fn note(nl: &'static str, en: &'static str, made_ago: u64) -> Written {
    Written {
        text: Words::new(nl, en),
        made_ago,
        pinned: false,
        open: false,
    }
}

/// How many of [`NOTES`] an ordinary day has: the first ones.
pub(super) const ORDINARY: usize = 5;

/// The note in the list of deleted notes, and how long ago it was made.
pub(super) const THROWN_AWAY: Words = Words::new(
    "Cadeau Mila\nIets voor in de tuin? Vraag Jonas.",
    "Present for Mila\nSomething for the garden? Ask Jonas.",
);
pub(super) const THROWN_AGO: u64 = 4_000;

pub(super) const NOTES: &[Written] = &[
    Written {
        pinned: true,
        open: true,
        ..note(
            "Oplevering Zeewind\n[x] Testronde plannen\n[x] Teksten nalopen\n\
             [ ] Instelscherm afmaken\n[ ] Demo voorbereiden\n[ ] Verslag naar Sanne",
            "Zeewind delivery\n[x] Plan the test round\n[x] Go over the texts\n\
             [ ] Finish the settings screen\n[ ] Prepare the demo\n[ ] Report to Sanne",
            2_950,
        )
    },
    note(
        "Overleg 10 november\nPlanning ligt vast tot vrijdag. Daan pakt de export op, \
         Priya de vertalingen. Open: wie test op een klein scherm?",
        "Meeting 10 November\nThe schedule is fixed until Friday. Daan takes the export, \
         Priya the translations. Open: who tests on a small screen?",
        25,
    ),
    note(
        "Idee: weekstrook\nLaat een lege dag ook zien, anders lijkt de week korter.",
        "Idea: week strip\nShow an empty day as well, or the week looks shorter.",
        190,
    ),
    note(
        "Boodschappen\n[ ] Koffie\n[ ] Havermelk\n[x] Brood\n[ ] Citroenen",
        "Groceries\n[ ] Coffee\n[ ] Oat milk\n[x] Bread\n[ ] Lemons",
        1_300,
    ),
    note(
        "Lezen\nArtikel over toegankelijke formulieren\nHoofdstuk 4 van het typografieboek\n\
         Aantekeningen van de workshop",
        "Reading\nArticle about accessible forms\nChapter 4 of the typography book\n\
         Notes from the workshop",
        8_700,
    ),
    note(
        "Alles wat nog moet gebeuren voordat we Zeewind vrijdag kunnen opleveren, in de \
         volgorde waarin het moet\nEerst de testronde, dan de teksten.",
        "Everything that still has to happen before we can deliver Zeewind on Friday, in \
         the order in which it has to happen\nFirst the test round, then the texts.",
        400,
    ),
    note(
        "Inpaklijst ontwerpdagen\n[ ] Laptop\n[ ] Oplader\n[ ] Schetsboek\n[ ] Stiften\n\
         [ ] Naamkaartje\n[ ] Treinkaartje\n[ ] Waterfles\n[ ] Regenjas\n[ ] Koptelefoon\n\
         [ ] Adapter\n[ ] Notitieboek\n[ ] Pennen\n[ ] Visitekaartjes\n[ ] Powerbank\n\
         [ ] Paraplu\n[ ] Lunch\n[ ] Fruit\n[ ] Sleutels\n[ ] Pasje\n[ ] Programma\n\
         [ ] Plattegrond\n[ ] Vest",
        "Packing list design days\n[ ] Laptop\n[ ] Charger\n[ ] Sketchbook\n[ ] Markers\n\
         [ ] Name badge\n[ ] Train ticket\n[ ] Water bottle\n[ ] Raincoat\n[ ] Headphones\n\
         [ ] Adapter\n[ ] Notebook\n[ ] Pens\n[ ] Business cards\n[ ] Power bank\n\
         [ ] Umbrella\n[ ] Lunch\n[ ] Fruit\n[ ] Keys\n[ ] Pass\n[ ] Programme\n\
         [ ] Floor plan\n[ ] Cardigan",
        1_500,
    ),
    note(
        "Kompas: eerste vragen\nWie gebruikt het? Hoe vaak? Wat doen ze nu?",
        "Kompas: first questions\nWho uses it? How often? What do they do now?",
        2_000,
    ),
    note(
        "Spaans les 7\nVerleden tijd: hablar, comer, vivir. Oefenen voor dinsdag.",
        "Spanish lesson 7\nPast tense: hablar, comer, vivir. Practise for Tuesday.",
        10_100,
    ),
    note(
        "Sneltoetsen\nCtrl+Shift+V voor de geschiedenis\nCtrl+Alt+N voor een notitie",
        "Shortcuts\nCtrl+Shift+V for the history\nCtrl+Alt+N for a note",
        12_000,
    ),
    note(
        "Verjaardag Mila\nZondag, brunch om elf uur. Bloemen meenemen.",
        "Mila's birthday\nSunday, brunch at eleven. Bring flowers.",
        14_000,
    ),
    note("Zwemmen donderdag 18:30", "Swimming Thursday 18:30", 20_000),
];
