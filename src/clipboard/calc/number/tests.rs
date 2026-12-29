use super::*;

fn literal(text: &str) -> Result<Literal, CalcError> {
    let chars: Vec<char> = text.chars().collect();
    assert_eq!(end_of(&chars, 0), chars.len(), "the number ends early");
    read(&chars)
}

fn clear(text: &str) -> (f64, Option<Decimal>, Option<char>) {
    match literal(text) {
        Ok(Literal::Clear {
            value,
            decimal,
            grouping,
        }) => (value, decimal, grouping),
        other => panic!("not a clear number: {other:?}"),
    }
}

#[test]
fn plain_whole_numbers_prove_no_style() {
    assert_eq!(clear("0"), (0.0, None, None));
    assert_eq!(clear("1234567"), (1_234_567.0, None, None));
}

#[test]
fn both_marks_together_read_one_way() {
    assert_eq!(
        clear("1.234,56"),
        (1234.56, Some(Decimal::Comma), Some('.'))
    );
    assert_eq!(
        clear("1,234.56"),
        (1234.56, Some(Decimal::Point), Some(','))
    );
    assert_eq!(
        clear("12.345.678,9"),
        (12_345_678.9, Some(Decimal::Comma), Some('.'))
    );
}

#[test]
fn a_repeated_mark_groups_thousands_and_implies_the_other_mark() {
    assert_eq!(
        clear("1.234.567"),
        (1_234_567.0, Some(Decimal::Comma), Some('.'))
    );
    assert_eq!(
        clear("1,234,567"),
        (1_234_567.0, Some(Decimal::Point), Some(','))
    );
}

#[test]
fn a_lone_mark_is_a_decimal_mark_unless_three_digits_follow() {
    assert_eq!(clear("1,5"), (1.5, Some(Decimal::Comma), None));
    assert_eq!(clear("2.75"), (2.75, Some(Decimal::Point), None));
    assert_eq!(clear("1.2345"), (1.2345, Some(Decimal::Point), None));
    assert_eq!(clear("1234.567"), (1234.567, Some(Decimal::Point), None));
    assert_eq!(clear("0.125"), (0.125, Some(Decimal::Point), None));
    assert_eq!(clear(".5"), (0.5, Some(Decimal::Point), None));
    assert_eq!(clear(",25"), (0.25, Some(Decimal::Comma), None));
}

#[test]
fn one_mark_before_three_digits_stays_unclear() {
    for (text, mark) in [
        ("1.234", Decimal::Point),
        ("12,345", Decimal::Comma),
        ("999.999", Decimal::Point),
    ] {
        let Ok(Literal::Unclear { mark: found, .. }) = literal(text) else {
            panic!("{text} should be unclear");
        };
        assert_eq!(found, mark);
    }
    let unclear = literal("1.234").unwrap();
    assert_eq!(unclear.value(None), None);
    assert_eq!(unclear.value(Some(Decimal::Point)), Some(1.234));
    assert_eq!(unclear.value(Some(Decimal::Comma)), Some(1234.0));
}

#[test]
fn spaces_group_thousands_in_every_usual_form() {
    assert_eq!(clear("1 234 567"), (1_234_567.0, None, Some(' ')));
    assert_eq!(clear("1 234,5"), (1234.5, Some(Decimal::Comma), Some(' ')));
    assert_eq!(
        clear("1\u{a0}234.5"),
        (1234.5, Some(Decimal::Point), Some('\u{a0}'))
    );
    assert_eq!(clear("12\u{202f}345"), (12_345.0, None, Some('\u{202f}')));
    assert_eq!(clear("1\u{2009}000"), (1000.0, None, Some('\u{2009}')));
}

#[test]
fn a_space_is_not_part_of_a_number_without_a_group_of_three() {
    for text in ["12 34", "1 2345", "1 23", "5 + 3"] {
        let chars: Vec<char> = text.chars().collect();
        assert!(end_of(&chars, 0) < chars.len(), "{text}");
    }
}

#[test]
fn wrong_grouping_is_refused() {
    for text in [
        "1.23.456",
        "12.34.56",
        "1,23,456",
        "1234.567.890",
        "1.234.56",
        "1,234.567.8",
        "1.234,567,8",
        "0.123.456",
        "1 234.567,8",
        "1.234 567",
    ] {
        assert_eq!(literal(text), Err(CalcError::Syntax), "{text}");
    }
}

#[test]
fn leading_zeros_are_refused() {
    for text in ["007", "0470", "00", "01.5", "00,5"] {
        assert_eq!(literal(text), Err(CalcError::Syntax), "{text}");
    }
    assert_eq!(clear("0,5"), (0.5, Some(Decimal::Comma), None));
}

#[test]
fn a_shared_style_settles_unclear_numbers() {
    let unclear = literal("1.234").unwrap();
    let comma = literal("2,5").unwrap();
    let point = literal("2.5").unwrap();

    let style = settle(&[unclear, comma]).unwrap();
    assert_eq!(style.decimal, Some(Decimal::Comma));
    assert_eq!(style.grouping, Some('.'));

    let style = settle(&[unclear, point]).unwrap();
    assert_eq!(style.decimal, Some(Decimal::Point));
    assert_eq!(style.grouping, None);
}

#[test]
fn nothing_to_settle_an_unclear_number_is_an_error() {
    let unclear = literal("1.234").unwrap();
    let whole = literal("5").unwrap();
    assert_eq!(settle(&[unclear, whole]), Err(CalcError::UnclearNumber));
    assert_eq!(settle(&[unclear, unclear]), Err(CalcError::UnclearNumber));
}

#[test]
fn two_decimal_marks_in_one_expression_are_an_error() {
    let comma = literal("1,5").unwrap();
    let point = literal("2.5").unwrap();
    assert_eq!(settle(&[comma, point]), Err(CalcError::UnclearNumber));
    let grouped = literal("1,234,567").unwrap();
    assert_eq!(settle(&[comma, grouped]), Err(CalcError::UnclearNumber));
}
