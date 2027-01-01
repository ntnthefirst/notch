//! Measuring and hit-testing real text. DirectWrite needs no window.

use super::*;
use crate::geometry::{Point, Rect};
use crate::theme::typography::{BODY, CAPTION, DISPLAY, HEADLINE, LAYOUT_CACHE, SIZES, TITLE};

const LONG_NL: &str = "Vergaderverzoek van de werkgroep arbeidsongeschiktheidsverzekeringen";

fn typesetter() -> Typesetter {
    Typesetter::new().unwrap()
}

fn width(text: &Typesetter, string: &str, style: crate::theme::TextStyle) -> f32 {
    text.layout(string, style, Fit::FREE).unwrap().size().width
}

#[test]
fn a_line_is_as_high_as_its_style_says_and_as_wide_as_its_letters() {
    let text = typesetter();
    for style in SIZES {
        let layout = text.layout("Agenda", style, Fit::FREE).unwrap();
        assert_eq!(layout.size().height, style.line, "{style:?}");
        assert_eq!(layout.line_height(), style.line);
        assert_eq!(layout.lines(), 1);
        assert!(!layout.is_trimmed());
        // Six letters are a few times wider than the type is high.
        let ratio = layout.size().width / style.size;
        assert!((2.0..5.0).contains(&ratio), "{ratio} for {style:?}");
    }
}

#[test]
fn the_baseline_is_on_a_whole_pixel_with_the_capitals_centred() {
    let text = typesetter();
    for style in SIZES {
        let layout = text.layout("H", style, Fit::FREE).unwrap();
        let baseline = layout.baseline();
        assert_eq!(baseline.fract(), 0.0, "{style:?}");
        // Capitals are about 0.7 of the size: the space above them and
        // below the baseline differs by less than a pixel.
        let above = baseline - 0.7 * style.size;
        let below = style.line - baseline;
        assert!((above - below).abs() <= 1.0, "{above} / {below}: {style:?}");
    }
}

#[test]
fn an_empty_text_still_has_one_line() {
    let text = typesetter();
    let layout = text.layout("", BODY, Fit::line(100.0)).unwrap();
    assert_eq!(layout.lines(), 1);
    assert_eq!(layout.size().width, 0.0);
    assert_eq!(layout.size().height, BODY.line);
    assert_eq!(
        layout.caret(0).unwrap(),
        Rect::new(0.0, 0.0, 0.0, BODY.line)
    );
}

#[test]
fn heavier_and_larger_text_is_wider() {
    let text = typesetter();
    assert!(width(&text, "Notities", BODY.strong()) > width(&text, "Notities", BODY));
    assert!(width(&text, "Notities", TITLE) > width(&text, "Notities", BODY.strong()));
    assert!(width(&text, "Notities", DISPLAY) > width(&text, "Notities", HEADLINE));
}

#[test]
fn one_line_is_trimmed_to_its_room_with_an_ellipsis() {
    let text = typesetter();
    let natural = width(&text, LONG_NL, BODY);
    let layout = text.layout(LONG_NL, BODY, Fit::line(120.0)).unwrap();
    assert!(natural > 120.0);
    assert!(layout.is_trimmed());
    assert_eq!(layout.lines(), 1);
    assert!(layout.size().width <= 120.0);
    // The ellipsis takes the place of letters: little room is left over.
    assert!(layout.size().width > 100.0);
    // Text that fits is left alone.
    let short = text.layout("Kort", BODY, Fit::line(120.0)).unwrap();
    assert!(!short.is_trimmed());
    assert_eq!(short.size().width, width(&text, "Kort", BODY));
}

#[test]
fn what_is_set_on_one_line_stays_there_whatever_breaks_are_in_it() {
    let text = typesetter();
    for spoken in [
        "Boek nu\nBekijk",
        "Boek nu\rBekijk",
        "Boek nu\u{2028}Bekijk",
    ] {
        for fit in [Fit::FREE, Fit::line(400.0)] {
            let layout = text.layout(spoken, BODY, fit).unwrap();
            assert_eq!(layout.lines(), 1, "{spoken:?}");
            assert_eq!(
                layout.size().width,
                width(&text, "Boek nu Bekijk", BODY),
                "{spoken:?}"
            );
        }
        // Where there is room for more lines, the breaks are kept.
        let layout = text.layout(spoken, BODY, Fit::lines(400.0, 3)).unwrap();
        assert_eq!(layout.lines(), 2, "{spoken:?}");
    }
}

#[test]
fn several_lines_are_clamped_and_the_last_one_is_trimmed() {
    let text = typesetter();
    let sentence = "Je agenda is leeg tot donderdag, daarna volgen drie afspraken op rij.";
    let free = text.layout(sentence, BODY, Fit::wrap(120.0)).unwrap();
    assert!(free.lines() > 2, "{} lines", free.lines());
    assert!(!free.is_trimmed());
    assert_eq!(free.size().height, free.lines() as f32 * BODY.line);
    let clamped = text.layout(sentence, BODY, Fit::lines(120.0, 2)).unwrap();
    assert_eq!(clamped.lines(), 2);
    assert!(clamped.is_trimmed());
    assert_eq!(clamped.size().height, 2.0 * BODY.line);
    assert!(clamped.size().width <= 120.0);
    // Room enough: nothing is cut.
    let roomy = text.layout(sentence, BODY, Fit::lines(120.0, 20)).unwrap();
    assert_eq!(roomy.lines(), free.lines());
    assert!(!roomy.is_trimmed());
}

#[test]
fn a_word_longer_than_the_line_is_broken_not_lost() {
    let text = typesetter();
    let word = "arbeidsongeschiktheidsverzekeringsmaatschappij";
    let layout = text.layout(word, BODY, Fit::wrap(80.0)).unwrap();
    assert!(layout.lines() > 1);
    assert!(layout.size().width <= 80.0);
}

#[test]
fn tabular_figures_are_all_equally_wide() {
    let text = typesetter();
    let style = DISPLAY.tabular();
    let ones = width(&text, "11:11", style);
    for other in ["00:00", "23:59", "08:47"] {
        assert_eq!(width(&text, other, style), ones, "{other}");
    }
    // One digit is exactly a fifth of five.
    let five = width(&text, "00000", style);
    assert!((width(&text, "7", style) * 5.0 - five).abs() < 0.01);
}

#[test]
fn centred_and_trailing_lines_move_inside_their_room() {
    let text = typesetter();
    let natural = width(&text, "Leeg", BODY);
    let start = text.layout("Leeg", BODY, Fit::line(200.0)).unwrap();
    let centre = text
        .layout("Leeg", BODY, Fit::line(200.0).centered())
        .unwrap();
    let end = text
        .layout("Leeg", BODY, Fit::line(200.0).trailing())
        .unwrap();
    assert_eq!(start.bounds().left(), 0.0);
    assert!((centre.bounds().left() - (200.0 - natural) / 2.0).abs() < 0.01);
    assert!((end.bounds().right() - 200.0).abs() < 0.01);
    for layout in [&start, &centre, &end] {
        assert!((layout.size().width - natural).abs() < 0.01);
    }
}

#[test]
fn carets_stand_between_letters_from_left_to_right() {
    let text = typesetter();
    let layout = text.layout("tandarts", BODY, Fit::FREE).unwrap();
    let mut last = -1.0;
    for index in 0..="tandarts".len() {
        let caret = layout.caret(index).unwrap();
        assert!(caret.left() > last, "index {index}");
        assert_eq!((caret.top(), caret.height()), (0.0, BODY.line));
        last = caret.left();
    }
    assert!((last - layout.size().width).abs() < 0.01);
}

#[test]
fn a_caret_after_a_line_break_stands_on_the_next_line() {
    let text = typesetter();
    let layout = text.layout("een\n", BODY, Fit::wrap(200.0)).unwrap();
    assert_eq!(layout.lines(), 2);
    let caret = layout.caret(4).unwrap();
    assert_eq!((caret.left(), caret.top()), (0.0, BODY.line));
    // Before the break it is still at the end of the first line.
    let before = layout.caret(3).unwrap();
    assert!(before.left() > 0.0);
    assert_eq!(before.top(), 0.0);
    let layout = text.layout("een\ntwee", BODY, Fit::wrap(200.0)).unwrap();
    assert_eq!(layout.caret(4).unwrap().top(), BODY.line);
}

#[test]
fn a_point_finds_the_nearest_gap_between_letters() {
    let text = typesetter();
    let string = "tandarts";
    let layout = text.layout(string, BODY, Fit::FREE).unwrap();
    for index in 0..string.len() {
        let here = layout.caret(index).unwrap().left();
        let next = layout.caret(index + 1).unwrap().left();
        let quarter = (next - here) / 4.0;
        let at = |x: f32| layout.index_at(Point::new(x, 10.0)).unwrap();
        assert_eq!(at(here + quarter), index);
        assert_eq!(at(next - quarter), index + 1);
    }
    // Outside the text: its nearest end.
    assert_eq!(layout.index_at(Point::new(-50.0, 10.0)).unwrap(), 0);
    assert_eq!(
        layout.index_at(Point::new(9000.0, 10.0)).unwrap(),
        string.len()
    );
}

#[test]
fn positions_are_bytes_also_past_accents_and_pairs() {
    let text = typesetter();
    // Two bytes for the accented letter, four for the face.
    let string = "caf\u{e9} \u{1f600} ok";
    let layout = text.layout(string, BODY, Fit::FREE).unwrap();
    let after_e = layout.caret(5).unwrap().left();
    let before_e = layout.caret(3).unwrap().left();
    assert!(after_e > before_e);
    // Inside the accented letter counts as before it.
    assert_eq!(layout.caret(4).unwrap().left(), before_e);
    let end = layout.caret(string.len()).unwrap().left();
    assert_eq!(
        layout.index_at(Point::new(end + 5.0, 5.0)).unwrap(),
        string.len()
    );
    // Every gap that a click can land in is a character boundary.
    let mut x = 0.0;
    while x < end {
        let index = layout.index_at(Point::new(x, 5.0)).unwrap();
        assert!(string.is_char_boundary(index), "{index} at {x}");
        x += 1.5;
    }
}

#[test]
fn a_selection_is_one_rectangle_per_line() {
    let text = typesetter();
    let string = "Eerste regel van de notitie en dan nog een tweede en een derde regel";
    let layout = text.layout(string, BODY, Fit::wrap(140.0)).unwrap();
    assert!(layout.lines() >= 3);
    let mut rects = vec![Rect::EMPTY];
    layout.selection(0..string.len(), &mut rects).unwrap();
    assert_eq!(rects.len(), layout.lines());
    for (line, rect) in rects.iter().enumerate() {
        assert_eq!(rect.top(), line as f32 * BODY.line);
        assert_eq!(rect.height(), BODY.line);
        assert!(rect.width() > 0.0 && rect.right() <= 141.0);
    }
    // Part of the first line.
    layout.selection(0..6, &mut rects).unwrap();
    assert_eq!(rects.len(), 1);
    let six = layout.caret(6).unwrap().left();
    assert!((rects[0].width() - six).abs() < 0.01);
    // Nothing selected: nothing to draw, and the old rectangles are gone.
    layout.selection(4..4, &mut rects).unwrap();
    assert!(rects.is_empty());
}

#[test]
fn a_selection_over_many_lines_is_complete() {
    let text = typesetter();
    let string = "een twee drie vier vijf zes zeven acht negen tien elf twaalf ".repeat(4);
    let layout = text.layout(&string, CAPTION, Fit::wrap(60.0)).unwrap();
    assert!(layout.lines() > 8);
    let mut rects = Vec::new();
    layout.selection(0..string.len(), &mut rects).unwrap();
    assert_eq!(rects.len(), layout.lines());
}

#[test]
fn right_to_left_and_mixed_scripts_are_laid_out() {
    let text = typesetter();
    let samples = [
        "\u{645}\u{631}\u{62d}\u{628}\u{627} \u{628}\u{627}\u{644}\u{639}\u{627}\u{644}\u{645}",
        "\u{5e9}\u{5dc}\u{5d5}\u{5dd} Notch 2026 \u{5e2}\u{5d5}\u{5dc}\u{5dd}",
        "\u{4f1a}\u{8b70} 14:30 \u{2014} vergadering",
        "na\u{ef}ve \u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467} e\u{301}",
        "\u{e01}\u{e33}\u{e25}\u{e31}\u{e07}\u{e42}\u{e2b}\u{e25}\u{e14}",
        "\u{202e}omgekeerd\u{202c} en \u{200f}gemengd",
    ];
    for sample in samples {
        for fit in [
            Fit::FREE,
            Fit::line(40.0),
            Fit::lines(40.0, 2),
            Fit::wrap(40.0),
        ] {
            let layout = text.layout(sample, BODY, fit).unwrap();
            assert!(layout.size().width > 0.0, "{sample:?}");
            let mut rects = Vec::new();
            layout.selection(0..sample.len(), &mut rects).unwrap();
            assert!(!rects.is_empty(), "{sample:?}");
            for (index, _) in sample.char_indices() {
                layout.caret(index).unwrap();
            }
            let hit = layout.index_at(Point::new(10.0, 5.0)).unwrap();
            assert!(sample.is_char_boundary(hit), "{sample:?}");
        }
    }
}

#[test]
fn hebrew_runs_from_right_to_left() {
    let text = typesetter();
    let string = "\u{5e9}\u{5dc}\u{5d5}\u{5dd}";
    let layout = text.layout(string, BODY, Fit::FREE).unwrap();
    // The first letter is the rightmost one: a caret before it stands at
    // the far end.
    let first = layout.caret(0).unwrap().left();
    let last = layout.caret(string.len() - 2).unwrap().left();
    assert!(first > last);
}

#[test]
fn the_same_question_gets_the_same_layout_back() {
    let text = typesetter();
    let first = text.layout("Vandaag", BODY, Fit::line(90.0)).unwrap();
    assert_eq!(text.cached(), 1);
    let again = text.layout("Vandaag", BODY, Fit::line(90.0)).unwrap();
    assert_eq!(text.cached(), 1);
    assert_eq!(first.raw(), again.raw());
    text.layout("Vandaag", BODY, Fit::line(91.0)).unwrap();
    text.layout("Vandaag", BODY.strong(), Fit::line(90.0))
        .unwrap();
    assert_eq!(text.cached(), 3);
}

#[test]
fn the_cache_is_bounded_and_is_emptied_on_release() {
    let text = typesetter();
    for number in 0..LAYOUT_CACHE + 50 {
        text.layout(&number.to_string(), CAPTION, Fit::FREE)
            .unwrap();
    }
    assert_eq!(text.cached(), LAYOUT_CACHE);
    text.release();
    assert_eq!(text.cached(), 0);
    // And it works again afterwards.
    let layout = text.layout("Weer open", BODY, Fit::FREE).unwrap();
    assert!(layout.size().width > 0.0);
}

#[test]
fn the_text_size_setting_enlarges_everything() {
    let text = typesetter();
    let normal = text.layout("Agenda", BODY, Fit::FREE).unwrap().size();
    text.set_text_scale(1.5);
    assert_eq!(text.cached(), 0);
    let large = text.layout("Agenda", BODY, Fit::FREE).unwrap();
    assert_eq!(large.size().height, 30.0);
    assert_eq!(large.line_height(), 30.0);
    let ratio = large.size().width / normal.width;
    assert!((1.4..1.6).contains(&ratio), "{ratio}");
    assert_eq!(large.baseline().fract(), 0.0);
}

#[test]
fn the_text_size_setting_stays_within_what_windows_offers() {
    let text = typesetter();
    for (asked, used) in [
        (0.5, 1.0),
        (1.0, 1.0),
        (2.25, 2.25),
        (9.0, 2.25),
        (f32::NAN, 1.0),
    ] {
        text.set_text_scale(asked);
        assert_eq!(text.text_scale(), used, "{asked}");
    }
    text.set_text_scale(2.25);
    assert_eq!(text.scaled(BODY).line, 45.0);
}
