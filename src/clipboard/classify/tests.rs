use super::*;

fn kinds(cases: &[(&str, Kind)]) {
    let wrong: Vec<_> = cases
        .iter()
        .map(|&(text, expected)| (text, expected, classify(text)))
        .filter(|(_, expected, found)| expected != found)
        .collect();
    assert!(wrong.is_empty(), "text, expected, found: {wrong:#?}");
}

#[test]
fn each_kind_is_recognised() {
    kinds(&[
        ("#ff8800", Kind::Colour),
        ("rgb(255, 136, 0)", Kind::Colour),
        ("hsl(32, 100%, 50%)", Kind::Colour),
        ("https://example.com/pad?x=1", Kind::Link),
        ("www.example.com", Kind::Link),
        ("29 december 2026", Kind::DateTime),
        ("tomorrow at 2pm", Kind::DateTime),
        ("morgen om 14u30", Kind::DateTime),
        ("12 * (3 + 4)", Kind::Calculation),
        ("1.234,56 + 10", Kind::Calculation),
        ("Naamsestraat 22, 3000 Leuven", Kind::Address),
        ("Damrak 1, 1012 LG Amsterdam", Kind::Address),
        (
            "1600 Pennsylvania Avenue NW, Washington, DC 20500",
            Kind::Address,
        ),
        ("const x = 5;", Kind::Code),
        ("fn main() {\n    println!(\"hi\");\n}", Kind::Code),
        ("Tot morgen!", Kind::Text),
        ("", Kind::Text),
    ]);
}

#[test]
fn the_stricter_kind_wins() {
    kinds(&[
        // A date, not 2026 minus 12 minus 29.
        ("2026-12-29", Kind::DateTime),
        ("29/12/2026", Kind::DateTime),
        ("14:30", Kind::DateTime),
        ("14:30 - 15:00", Kind::DateTime),
        // A colour, not a comment or a heading.
        ("#123", Kind::Colour),
        ("#abc", Kind::Colour),
        // A colour, not a call.
        ("rgb(1, 2, 3)", Kind::Colour),
        // A link, not code with dots and slashes.
        ("https://example.com/a(b)/c;d=1", Kind::Link),
        // A sum, not an assignment.
        ("2 + 2 =", Kind::Calculation),
        ("sqrt(16) + 1", Kind::Calculation),
    ]);
}

#[test]
fn numbers_that_work_out_but_ask_nothing_stay_text() {
    kinds(&[
        ("24/7", Kind::Text),
        ("1/2", Kind::Text),
        ("10-3", Kind::Text),
        ("2024-2025", Kind::Text),
        ("10\u{2013}12", Kind::Text),
        ("555-1234", Kind::Text),
        ("555 123-4567", Kind::Text),
        ("+1-555-123-4567", Kind::Text),
        ("+32 470 123 456", Kind::Text),
        ("1920x1080", Kind::Text),
        ("3x4", Kind::Text),
        ("42", Kind::Text),
        ("-5", Kind::Text),
        ("50%", Kind::Text),
        ("1.234,56", Kind::Text),
        ("(12)", Kind::Text),
        ("2(3)", Kind::Text),
    ]);
}

#[test]
fn a_free_standing_sign_makes_a_sum() {
    for text in [
        "10 - 3",
        "24 / 7",
        "3 x 4",
        "1920 x 1080",
        "10\u{2212}3 =",
        "100/4=",
        "5+3",
        "2*3",
        "6\u{f7}2",
        "5\u{b2}",
        "\u{221a}16",
        "100 + 21%",
        "(10-3)*2",
        "  7 \u{d7} 6  ",
    ] {
        assert!(calculation(text).is_some(), "{text}");
        assert_eq!(classify(text), Kind::Calculation, "{text}");
    }
}

#[test]
fn the_answer_comes_with_the_sum() {
    let outcome = calculation("12 * (3 + 4)").map(|outcome| outcome.value);
    assert_eq!(outcome, Some(84.0));
    assert_eq!(calculation("12 * (3 + "), None);
    assert_eq!(calculation("twaalf maal zeven"), None);
}

#[test]
fn a_sentence_that_mentions_something_stays_text() {
    kinds(&[
        (
            "Kijk eens op https://example.com als je tijd hebt",
            Kind::Text,
        ),
        ("De kleur is #ff8800, denk ik", Kind::Text),
        (
            "We zien elkaar op 29 december 2026 in Leuven, tot dan",
            Kind::Text,
        ),
        ("Is 2 + 2 echt 4?", Kind::Text),
        (
            "Ik woon in de Naamsestraat, vlak bij het station",
            Kind::Text,
        ),
    ]);
}

#[test]
fn text_outside_ascii_is_classified_without_trouble() {
    kinds(&[
        ("\u{1f600}", Kind::Text),
        (
            "\u{65e5}\u{672c}\u{8a9e}\u{306e}\u{30c6}\u{30ad}\u{30b9}\u{30c8}",
            Kind::Text,
        ),
        ("\u{645}\u{631}\u{62d}\u{628}\u{627}", Kind::Text),
        ("e\u{301}\u{301}\u{301}", Kind::Text),
        ("\u{ff11}\u{ff0b}\u{ff11}", Kind::Text),
        ("\u{0}\u{1}\u{2}", Kind::Text),
        ("\u{202e}moc.elpmaxe//:sptth", Kind::Text),
    ]);
}

#[test]
fn a_very_long_text_is_classified_quickly_as_what_its_start_says() {
    let prose = "Dit is een gewone zin over niets in het bijzonder. ".repeat(40_000);
    assert_eq!(classify(&prose), Kind::Text);
    let one_line_of_code = format!("const data = [{}];", "1, ".repeat(400_000));
    assert_eq!(classify(&one_line_of_code), Kind::Code);
}
