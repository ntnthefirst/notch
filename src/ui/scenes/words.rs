//! Words that are too long for their place, in both languages, and the
//! sizes and weights of the type.

use super::{SHELL, show, stage};
use crate::dev::scenes::Variant;
use crate::edit::{Editor, Mode};
use crate::geometry::{Rect, Size};
use crate::icons::Icon;
use crate::render::text::TextAlign;
use crate::render::{Canvas, Result};
use crate::strings::Lang;
use crate::theme::gallery::{COLUMN, NARROW, PAD};
use crate::theme::kit::{CHIP, CONTROL, HEADER, ICON_BUTTON, ROW, ROW_TALL, SPACE, SPACE_ZONE};
use crate::theme::typography::{BODY, CAPTION, SIZES, TITLE};
use crate::ui::layout::{Align, Track, column, place, row};
use crate::ui::{
    Button, Field, Id, Interaction, Kit, Label, Pointing, Row, SWITCH, Status, Tone, Ui,
};

const HEIGHT: f32 = 372.0;
const TOOLTIP_ROOM: f32 = 4.0 * CAPTION.line;
pub(super) const SIZE: Size = stage(2.0 * COLUMN + PAD, HEIGHT);
pub(super) const TYPE_SIZE: Size = stage(2.0 * COLUMN + PAD, 248.0);

const FIELD: Id = Id::new("field");
const HELP: Id = Id::new("help");

/// Everything on the sheet, in one language.
struct Words {
    button: &'static str,
    primary: &'static str,
    chip: &'static str,
    segments: [&'static str; 3],
    row: (&'static str, &'static str, &'static str),
    setting: &'static str,
    header: &'static str,
    title: &'static str,
    two_lines: &'static str,
    three_lines: &'static str,
    field: &'static str,
    failed: (&'static str, &'static str, &'static str),
    tooltip: &'static str,
}

const DUTCH: Words = Words {
    button: "Alle herinneringen van vandaag afvinken",
    primary: "Agenda-abonnement toevoegen",
    chip: "Persoonlijke afspraken",
    segments: ["Vandaag en morgen", "Komende week", "Hele maand"],
    row: (
        "Kwartaaloverleg met het hele team over de planning",
        "Vergaderruimte op de derde verdieping, naast de keuken",
        "09:30\u{2013}11:00",
    ),
    setting: "Meldingen van agenda-afspraken tonen",
    header: "Gebeurtenissen van de afgelopen zeven dagen in je agenda",
    title: "Notitie over de verbouwing van de badkamer",
    two_lines: "Vergeet niet de aannemer te bellen over de tegels, de kraan en de nieuwe \
                verlichting voordat het weekend begint.",
    three_lines: "Je agenda wordt elk kwartier bijgewerkt zolang je computer verbinding \
                  heeft. Afspraken die je hier ziet, komen uit de agenda's die je zelf hebt \
                  toegevoegd; er wordt niets naar buiten gestuurd en niets bewaard buiten \
                  deze computer.",
    field: "Onthoud dit: verzekeringspapieren opsturen voor vrijdag",
    failed: (
        "De agenda kon niet worden bijgewerkt",
        "Je computer heeft geen verbinding met internet. Controleer je wifi of \
         netwerkkabel en probeer het daarna opnieuw; je afspraken blijven intussen \
         gewoon zichtbaar.",
        "Opnieuw proberen",
    ),
    tooltip: "Maakt een nieuwe notitie en zet de aanwijzer er meteen in, zodat je kunt \
              typen zonder eerst te klikken. Werkt ook met Ctrl+N wanneer het paneel open \
              is, en met de knop in het menu.",
};

const ENGLISH: Words = Words {
    button: "Mark all of today's reminders as done",
    primary: "Add calendar subscription",
    chip: "Personal appointments",
    segments: ["Today and tomorrow", "Coming week", "Whole month"],
    row: (
        "Quarterly meeting with the whole team about planning",
        "Meeting room on the third floor, next to the kitchen",
        "09:30\u{2013}11:00",
    ),
    setting: "Show notifications for calendar events",
    header: "Events of the past seven days in your calendar",
    title: "Note about the bathroom renovation",
    two_lines: "Don't forget to call the contractor about the tiles, the tap and the new \
                lighting before the weekend starts.",
    three_lines: "Your calendar is updated every quarter of an hour while your computer is \
                  connected. The events you see here come from the calendars you added \
                  yourself; nothing is sent out and nothing is kept outside this computer.",
    field: "Remember this: send the insurance papers before Friday",
    failed: (
        "The calendar could not be updated",
        "Your computer is not connected to the internet. Check your wifi or network \
         cable and try again after that; your events stay visible in the meantime.",
        "Try again",
    ),
    tooltip: "Makes a new note and puts the caret in it right away, so you can type \
              without clicking first. Also works with Ctrl+N while the panel is open, and \
              with the button in the menu.",
};

pub(super) fn draw(canvas: &Canvas<'_>, variant: &Variant) -> Result<Kit> {
    let words = match variant.lang {
        Lang::Nl => &DUTCH,
        Lang::En => &ENGLISH,
    };
    show(canvas, variant, &SHELL, pose, |ui, area| {
        page(ui, area, words)
    })
}

fn pose(input: &mut Interaction) {
    let focus = Pointing {
        focused: true,
        ring: true,
        ..Pointing::default()
    };
    input.pose(FIELD, focus);
    input.set_focus(Some(HELP), true);
}

fn page(ui: &mut Ui<'_>, area: Rect, words: &Words) -> Result<()> {
    let [left, right] = row(area, PAD, [Track::Flex(1.0); 2]);
    controls(ui, left, words)?;
    reading(ui, right, words)
}

/// Controls whose labels do not fit.
fn controls(ui: &mut Ui<'_>, area: Rect, words: &Words) -> Result<()> {
    let id = Id::new("controls");
    let [buttons, chip, tabs, header, event, setting, field, _, help] = column(
        area,
        SPACE,
        [
            Track::Fixed(CONTROL),
            Track::Fixed(CHIP),
            Track::Fixed(CONTROL),
            Track::Fixed(HEADER),
            Track::Fixed(ROW_TALL),
            Track::Fixed(ROW),
            Track::Fixed(CONTROL),
            // Room for the tooltip of the button below.
            Track::Fixed(TOOLTIP_ROOM),
            Track::Fixed(ICON_BUTTON),
        ],
    );
    let [first, second] = row(buttons, SPACE_ZONE, [Track::Fixed(NARROW); 2]);
    ui.button(id.item(0), first, Button::new(words.button))?;
    ui.button(id.item(1), second, Button::new(words.primary).primary())?;
    let narrow = place(Size::new(NARROW, CHIP), chip, Align::Start, Align::Center);
    ui.chip(id.item(2), narrow, words.chip, true, false)?;
    ui.segmented(id.item(3), tabs, "Periode", &words.segments, 1, false)?;
    ui.section_header(header, words.header)?;
    let (title, subtitle, value) = words.row;
    let long = Row::new(title).subtitle(subtitle).value(value);
    ui.row(id.item(4), event, long)?;
    let slots = ui.row(
        id.item(5),
        setting,
        Row::new(words.setting).trailing(SWITCH.width),
    )?;
    ui.switch(id.item(6), slots.trailing, words.setting, true, false)?;
    let note = Editor::with_text(Mode::SingleLine, words.field);
    ui.text_field(FIELD, field, &Field::new("Notitie", &note))?;
    let button = place(
        Size::new(ICON_BUTTON, ICON_BUTTON),
        help,
        Align::Center,
        Align::Center,
    );
    let add = Button::new("Toevoegen").detail(words.tooltip);
    ui.icon_button(HELP, button, add, Icon::Add)
}

/// Text of one, two and three lines, and a state with much to say.
fn reading(ui: &mut Ui<'_>, area: Rect, words: &Words) -> Result<()> {
    let [title, two, three, failed] = column(
        area,
        SPACE_ZONE,
        [
            Track::Fixed(TITLE.line),
            Track::Fixed(2.0 * BODY.line),
            Track::Fixed(3.0 * CAPTION.line),
            Track::Flex(1.0),
        ],
    );
    ui.label(title, Label::new(words.title).style(TITLE))?;
    ui.label(two, Label::new(words.two_lines).lines(2))?;
    let small = Label::new(words.three_lines)
        .style(CAPTION)
        .tone(Tone::Secondary);
    ui.label(three, small.lines(3))?;
    let (what, why, action) = words.failed;
    let wrong = Status::failed(what, why)
        .icon(Icon::Error, Tone::Negative)
        .action(Id::new("retry"), action);
    ui.status(Id::new("failed"), failed, wrong)
}

pub(super) fn draw_type(canvas: &Canvas<'_>, variant: &Variant) -> Result<Kit> {
    show(canvas, variant, &SHELL, |_| {}, type_page)
}

/// Every size in both weights, figures that keep their width, and
/// scripts the main font does not have.
fn type_page(ui: &mut Ui<'_>, area: Rect) -> Result<()> {
    let names = [
        "Bijschrift 12",
        "Tekst 14",
        "Titel 16",
        "Kop 20",
        "Groot 28",
    ];
    let mut top = area.top();
    for (style, name) in SIZES.into_iter().zip(names) {
        let line = Rect::new(area.left(), top, area.width(), style.line);
        top += style.line + SPACE;
        let [caption, regular, strong] = row(
            line,
            SPACE_ZONE,
            [Track::Fixed(NARROW), Track::Flex(1.0), Track::Flex(1.0)],
        );
        ui.label(
            caption,
            Label::new(name).style(CAPTION).tone(Tone::Tertiary),
        )?;
        let sample = "Agenda 12:48";
        ui.label(regular, Label::new(sample).style(style).id(Id::new(name)))?;
        let id = Id::new(name).child("strong");
        ui.label(strong, Label::new(sample).style(style.strong()).id(id))?;
    }
    let figures = ["1.111.111,11", "9.876.543,20", "0.000.000,00"];
    for (index, text) in figures.into_iter().enumerate() {
        let line = Rect::new(area.left(), top, NARROW + COLUMN / 2.0, BODY.line);
        top += BODY.line;
        let [caption, amount] = row(line, SPACE_ZONE, [Track::Fixed(NARROW), Track::Flex(1.0)]);
        if index == 0 {
            let name = Label::new("Cijfers in kolom");
            ui.label(caption, name.style(CAPTION).tone(Tone::Tertiary))?;
        }
        let label = Label::new(text).style(BODY.tabular());
        ui.label(
            amount,
            Label {
                align: TextAlign::End,
                ..label
            },
        )?;
    }
    let line = Rect::new(area.left(), top + SPACE, area.width(), BODY.line);
    let [caption, scripts] = row(line, SPACE_ZONE, [Track::Fixed(NARROW), Track::Flex(1.0)]);
    ui.label(
        caption,
        Label::new("Andere schriften")
            .style(CAPTION)
            .tone(Tone::Tertiary),
    )?;
    let mixed = "Tokio \u{6771}\u{4eac} \u{00b7} \u{05e9}\u{05dc}\u{05d5}\u{05dd} \u{00b7} \
                 \u{0645}\u{0631}\u{062d}\u{0628}\u{0627} \u{00b7} \u{0391}\u{03b8}\u{03ae}\u{03bd}\u{03b1}";
    ui.label(scripts, Label::new(mixed))?;
    Ok(())
}
