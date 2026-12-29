//! Lengths, counts and depths.

use super::testing::{element, problem, read, with};
use super::*;
use crate::theme::widgets as theme;

/// Checks the longest length of a text in an element. Each case is where
/// the text goes, with `@` in its place, the path of that field, and the
/// most characters it takes.
fn longest(cases: &[(&str, &str, usize)]) {
    for (shape, path, most) in cases {
        let fits = element(&shape.replace('@', &"x".repeat(*most)));
        assert!(read(&fits).is_ok(), "{shape}");
        let too_long = element(&shape.replace('@', &"x".repeat(most + 1)));
        assert_eq!(
            problem(&too_long),
            (format!("elements[0]{path}"), Reason::TooLong(*most)),
            "{shape}"
        );
    }
}

#[test]
fn the_texts_of_a_text_and_a_stat_have_a_longest_length() {
    let label = theme::LABEL_MAX_CHARS;
    longest(&[
        (
            r#"{"type":"text","text":"@"}"#,
            ".text",
            theme::TEXT_MAX_CHARS,
        ),
        (r#"{"type":"stat","value":"@"}"#, ".value", label),
        (
            r#"{"type":"stat","value":"1","label":"@"}"#,
            ".label",
            label,
        ),
        (
            r#"{"type":"stat","value":"1","unit":"@"}"#,
            ".unit",
            theme::UNIT_MAX_CHARS,
        ),
    ]);
}

#[test]
fn the_texts_of_the_other_elements_have_a_longest_length() {
    let label = theme::LABEL_MAX_CHARS;
    longest(&[
        (
            r#"{"type":"progress","value":1,"text":"@"}"#,
            ".text",
            label,
        ),
        (
            r#"{"type":"progress","value":1,"label":"@"}"#,
            ".label",
            label,
        ),
        (r#"{"type":"ring","value":1,"text":"@"}"#, ".text", label),
        (r#"{"type":"ring","value":1,"label":"@"}"#, ".label", label),
        (
            r#"{"type":"button","action":"a","label":"@"}"#,
            ".label",
            label,
        ),
        (
            r#"{"type":"list","items":[{"label":"@"}]}"#,
            ".items[0].label",
            label,
        ),
        (
            r#"{"type":"list","items":[{"label":"x","value":"@"}]}"#,
            ".items[0].value",
            label,
        ),
    ]);
}

#[test]
fn a_title_has_a_longest_length_in_characters() {
    let title = |text: &str| with(&format!(r#""title":"{text}""#));
    assert!(read(&title(&"x".repeat(theme::TITLE_MAX_CHARS))).is_ok());
    assert_eq!(
        problem(&title(&"x".repeat(theme::TITLE_MAX_CHARS + 1))),
        ("title".to_owned(), Reason::TooLong(theme::TITLE_MAX_CHARS))
    );
    // Length is counted in characters, not bytes.
    let accents = "\u{e9}".repeat(theme::TITLE_MAX_CHARS);
    assert!(read(&title(&accents)).is_ok());
}

#[test]
fn texts_cannot_be_blank() {
    for blank in ["", " ", "   ", "\u{a0}"] {
        let text = with(&format!(r#""title":"{blank}""#));
        assert_eq!(
            problem(&text),
            ("title".to_owned(), Reason::Empty),
            "{blank:?}"
        );
    }
    assert_eq!(
        problem(&element(r#"{"type":"text","text":""}"#)),
        ("elements[0].text".to_owned(), Reason::Empty)
    );
}

#[test]
fn lists_have_a_longest_length() {
    let texts = |count: usize| vec![r#"{"type":"text","text":"x"}"#; count].join(",");
    let widget = |elements: &str| format!(r#"{{"id":"w","title":"T","elements":[{elements}]}}"#);
    assert!(read(&widget(&texts(theme::ELEMENTS_MAX))).is_ok());
    assert_eq!(
        problem(&widget(&texts(theme::ELEMENTS_MAX + 1))),
        ("elements".to_owned(), Reason::TooMany(theme::ELEMENTS_MAX))
    );
    assert_eq!(problem(&widget("")), ("elements".to_owned(), Reason::Empty));

    let row = |count: usize| format!(r#"{{"type":"row","items":[{}]}}"#, texts(count));
    assert!(read(&widget(&row(theme::ROW_ITEMS_MAX))).is_ok());
    assert_eq!(
        problem(&widget(&row(theme::ROW_ITEMS_MAX + 1))),
        (
            "elements[0].items".to_owned(),
            Reason::TooMany(theme::ROW_ITEMS_MAX)
        )
    );
    assert_eq!(
        problem(&widget(r#"{"type":"row","items":[]}"#)),
        ("elements[0].items".to_owned(), Reason::Empty)
    );

    let list = |count: usize| {
        let items = vec![r#"{"label":"x"}"#; count].join(",");
        format!(r#"{{"type":"list","items":[{items}]}}"#)
    };
    assert!(read(&widget(&list(theme::LIST_ITEMS_MAX))).is_ok());
    assert_eq!(
        problem(&widget(&list(theme::LIST_ITEMS_MAX + 1))),
        (
            "elements[0].items".to_owned(),
            Reason::TooMany(theme::LIST_ITEMS_MAX)
        )
    );

    let chart = |count: usize| {
        let values = vec!["1"; count].join(",");
        format!(r#"{{"type":"chart","values":[{values}]}}"#)
    };
    assert!(read(&widget(&chart(theme::CHART_POINTS_MAX))).is_ok());
    assert_eq!(
        problem(&widget(&chart(theme::CHART_POINTS_MAX + 1))),
        (
            "elements[0].values".to_owned(),
            Reason::TooMany(theme::CHART_POINTS_MAX)
        )
    );
    assert_eq!(
        problem(&widget(r#"{"type":"chart","values":[]}"#)),
        ("elements[0].values".to_owned(), Reason::Empty)
    );
}

#[test]
fn a_widget_holds_only_so_many_elements_in_all() {
    let row = format!(
        r#"{{"type":"row","items":[{}]}}"#,
        [r#"{"type":"text","text":"x"}"#; theme::ROW_ITEMS_MAX].join(",")
    );
    let per_row = theme::ROW_ITEMS_MAX + 1;
    let rows = theme::ELEMENTS_TOTAL_MAX / per_row;
    let widget = |rows: usize, extra: &str| {
        let mut elements = vec![row.clone(); rows];
        elements.extend((!extra.is_empty()).then(|| extra.to_owned()));
        format!(
            r#"{{"id":"w","title":"T","elements":[{}]}}"#,
            elements.join(",")
        )
    };
    let left = theme::ELEMENTS_TOTAL_MAX - rows * per_row;
    let filler = format!(
        r#"{{"type":"row","items":[{}]}}"#,
        vec![r#"{"type":"text","text":"x"}"#; left].join(",")
    );
    assert!(read(&widget(rows, "")).is_ok());
    // One row more than fits: the count runs over inside it.
    let (path, reason) = problem(&widget(rows, &filler));
    assert_eq!(reason, Reason::TooMany(theme::ELEMENTS_TOTAL_MAX));
    assert!(path.starts_with(&format!("elements[{rows}]")), "{path}");
}

#[test]
fn rows_nest_only_so_deep() {
    let leaf = r#"{"type":"text","text":"x"}"#;
    let nest = |depth: usize| {
        (0..depth).fold(leaf.to_owned(), |inner, _| {
            format!(r#"{{"type":"row","items":[{inner}]}}"#)
        })
    };
    assert_eq!(theme::ROW_DEPTH_MAX, 2);
    assert!(read(&element(&nest(1))).is_ok());
    assert!(read(&element(&nest(2))).is_ok());
    assert_eq!(
        problem(&element(&nest(3))),
        ("elements[0].items[0].items[0]".to_owned(), Reason::TooDeep)
    );
    assert_eq!(problem(&element(&nest(9))).1, Reason::TooDeep);
}

#[test]
fn text_lines_have_a_range() {
    for lines in 1..=theme::TEXT_LINES_MAX {
        assert!(
            read(&element(&format!(
                r#"{{"type":"text","text":"x","lines":{lines}}}"#
            )))
            .is_ok()
        );
    }
    for lines in ["0", "5", "-1", "1000000000000000000000"] {
        assert_eq!(
            problem(&element(&format!(
                r#"{{"type":"text","text":"x","lines":{lines}}}"#
            ))),
            (
                "elements[0].lines".to_owned(),
                Reason::Range(1.0, theme::TEXT_LINES_MAX as f64)
            ),
            "{lines}"
        );
    }
}
