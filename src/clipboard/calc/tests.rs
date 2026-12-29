use super::*;

fn value(text: &str) -> f64 {
    match evaluate(text) {
        Ok(outcome) => outcome.value,
        Err(error) => panic!("{text} gives {error:?}"),
    }
}

fn error(text: &str) -> CalcError {
    match evaluate(text) {
        Ok(outcome) => panic!("{text} gives {}", outcome.value),
        Err(error) => error,
    }
}

fn shown(text: &str, fallback: Decimal) -> String {
    match evaluate(text) {
        Ok(outcome) => outcome.format(fallback),
        Err(error) => panic!("{text} gives {error:?}"),
    }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn the_four_operations_follow_the_usual_order() {
    for (text, expected) in [
        ("1 + 2", 3.0),
        ("2 + 3 * 4", 14.0),
        ("(2 + 3) * 4", 20.0),
        ("10 / 4", 2.5),
        ("10 - 4 - 3", 3.0),
        ("100 / 10 / 5", 2.0),
        ("2*3+4*5", 26.0),
        ("-3 + 5", 2.0),
        ("5 - -3", 8.0),
        ("+5 + 1", 6.0),
    ] {
        assert!(close(value(text), expected), "{text}");
    }
}

#[test]
fn other_spellings_of_the_operators_work() {
    for (text, expected) in [
        ("2 x 3", 6.0),
        ("2X3", 6.0),
        ("2 \u{d7} 3", 6.0),
        ("2 \u{b7} 3", 6.0),
        ("6 \u{f7} 2", 3.0),
        ("7 \u{2212} 2", 5.0),
        ("8 \u{2013} 3", 5.0),
        ("1920x1080", 2_073_600.0),
    ] {
        assert!(close(value(text), expected), "{text}");
    }
}

#[test]
fn powers_group_from_the_right_and_bind_tighter_than_a_sign() {
    for (text, expected) in [
        ("2^10", 1024.0),
        ("2**3", 8.0),
        ("2^3^2", 512.0),
        ("-2^2", -4.0),
        ("(-2)^2", 4.0),
        ("2^-1", 0.5),
        ("5\u{b2}", 25.0),
        ("2\u{b3}", 8.0),
        ("3\u{b2} + 4\u{b2}", 25.0),
        ("9^0,5", 3.0),
    ] {
        assert!(close(value(text), expected), "{text}");
    }
}

#[test]
fn the_few_functions_work_with_and_without_brackets() {
    for (text, expected) in [
        ("\u{221a}16", 4.0),
        ("\u{221a}(9 + 7)", 4.0),
        ("sqrt(2 + 7)", 3.0),
        ("SQRT 16", 4.0),
        ("abs(-3)", 3.0),
        ("round(2,5)", 3.0),
        ("round(-2.4)", -2.0),
        ("2\u{221a}9", 6.0),
        ("\u{221a}16\u{b2}", 16.0),
    ] {
        assert!(close(value(text), expected), "{text}");
    }
}

#[test]
fn brackets_multiply_without_a_sign() {
    assert!(close(value("2(3 + 4)"), 14.0));
    assert!(close(value("(1 + 2)(3 + 4)"), 21.0));
}

#[test]
fn a_percentage_in_a_sum_is_a_share_of_what_stands_before_it() {
    for (text, expected) in [
        ("100 + 21%", 121.0),
        ("200 - 10%", 180.0),
        ("80 * 50%", 40.0),
        ("50% * 80", 40.0),
        ("100 / 50%", 200.0),
        ("100 + (21%)", 100.21),
        ("50 + 10% + 10%", 60.5),
        ("20% + 5", 5.2),
    ] {
        assert!(close(value(text), expected), "{text}");
    }
}

#[test]
fn both_decimal_styles_are_read_without_guessing() {
    for (text, expected) in [
        ("1.234,56 + 1", 1235.56),
        ("1,234.56 + 1", 1235.56),
        ("1,5 + 1,5", 3.0),
        ("1.5 + 1.5", 3.0),
        (".5 + .5", 1.0),
        ("1.234.567 + 1", 1_234_568.0),
        ("1,234,567 * 2", 2_469_134.0),
        ("1 234,5 + 0,5", 1235.0),
        ("10\u{a0}000 / 4", 2500.0),
        ("0.125 * 8", 1.0),
    ] {
        assert!(close(value(text), expected), "{text}");
    }
}

#[test]
fn an_unclear_number_is_settled_by_its_neighbours_or_refused() {
    assert!(close(value("1.234 + 2,5"), 1236.5));
    assert!(close(value("1.234 + 2.5"), 3.734));
    assert!(close(value("1,234 + 2.5"), 1236.5));
    assert!(close(value("1,234 + 2,5"), 3.734));
    for text in ["1.234 + 1", "1.500 + 2.300", "12,345 * 2", "1,5 + 2.5"] {
        assert_eq!(error(text), CalcError::UnclearNumber, "{text}");
    }
}

#[test]
fn a_single_trailing_equals_sign_is_allowed() {
    assert!(close(value("12 * 3 ="), 36.0));
    assert!(close(value("2+2="), 4.0));
    for text in ["2 + 2 = 4", "= 2 + 2", "2 + 2 ==", "="] {
        assert_eq!(error(text), CalcError::Syntax, "{text}");
    }
}

#[test]
fn text_that_is_not_arithmetic_is_refused() {
    for text in [
        "abc",
        "2 +",
        "* 2",
        "(1 + 2",
        "1 + 2)",
        "()",
        "2 2",
        "(555) 123-4567",
        "x + 1",
        "2 * pi",
        "1 + 2; rm",
        "12.34.56 + 1",
        "007 + 1",
        "0470-12-34-56",
        "+32 470 12 34 56",
        "192.168.1.1",
        "1, 2, 3",
        "5 %% x",
        "sqrt",
        "\u{221a}-4",
    ] {
        assert_eq!(error(text), CalcError::Syntax, "{text}");
    }
}

#[test]
fn impossible_arithmetic_is_an_error_not_a_crash() {
    assert_eq!(error("1 / 0"), CalcError::DivisionByZero);
    assert_eq!(error("5 / (2 - 2)"), CalcError::DivisionByZero);
    assert_eq!(error("0^-1"), CalcError::DivisionByZero);
    assert_eq!(error("sqrt(-4)"), CalcError::NotReal);
    assert_eq!(error("(-8)^0,5"), CalcError::NotReal);
    assert_eq!(error("10^400"), CalcError::OutOfRange);
    assert_eq!(error("10^15"), CalcError::OutOfRange);
    assert_eq!(error("10^200 * 10^200"), CalcError::OutOfRange);
    assert_eq!(error("999999999 * 999999999"), CalcError::OutOfRange);
}

#[test]
fn empty_and_oversized_input_is_refused_up_front() {
    assert_eq!(error(""), CalcError::Empty);
    assert_eq!(error(" \t\n"), CalcError::Empty);
    let long = "1+".repeat(CALC_MAX_LENGTH) + "1";
    assert_eq!(error(&long), CalcError::TooLong);
    let fits = "1+".repeat(CALC_MAX_LENGTH / 2 - 1) + "1";
    assert!(close(value(&fits), (CALC_MAX_LENGTH / 2) as f64));
}

#[test]
fn nesting_is_bounded() {
    let depth = crate::theme::clipboard::CALC_MAX_DEPTH;
    let nested = |levels: usize| "(".repeat(levels) + "1 + 1" + &")".repeat(levels);
    assert!(close(value(&nested(depth)), 2.0));
    assert_eq!(error(&nested(depth + 1)), CalcError::TooDeep);
    assert_eq!(error(&("-".repeat(depth + 1) + "5")), CalcError::TooDeep);
    assert_eq!(error(&("2^".repeat(depth + 1) + "2")), CalcError::TooDeep);
    assert_eq!(
        error(&("\u{221a}".repeat(depth + 1) + "2")),
        CalcError::TooDeep
    );
}

#[test]
fn operations_are_counted() {
    for (text, expected) in [
        ("5", 0),
        ("-5", 0),
        ("50%", 0),
        ("(5)", 0),
        ("1.234,56", 0),
        ("5\u{b2}", 1),
        ("\u{221a}9", 1),
        ("1 + 2 + 3", 2),
        ("2(3)", 1),
    ] {
        assert_eq!(evaluate(text).map(|o| o.operations), Ok(expected), "{text}");
    }
}

#[test]
fn the_result_follows_the_decimal_style_of_the_input() {
    assert_eq!(shown("7,5 / 2", Decimal::Point), "3,75");
    assert_eq!(shown("7.5 / 2", Decimal::Comma), "3.75");
    assert_eq!(shown("7 / 2", Decimal::Comma), "3,5");
    assert_eq!(shown("7 / 2", Decimal::Point), "3.5");
    assert_eq!(evaluate("7 / 2").unwrap().decimal(), None);
    assert_eq!(evaluate("7,0 / 2").unwrap().decimal(), Some(Decimal::Comma));
}

#[test]
fn the_result_groups_thousands_when_the_input_did() {
    assert_eq!(shown("1.234,56 * 2", Decimal::Point), "2.469,12");
    assert_eq!(shown("1,234.5 * 2", Decimal::Comma), "2,469");
    assert_eq!(shown("1.000.000 / 3", Decimal::Point), "333.333,333333");
    assert_eq!(shown("1 234 * 2", Decimal::Comma), "2 468");
    assert_eq!(shown("1.234 + 2,5", Decimal::Point), "1.236,5");
    assert_eq!(shown("1000 * 1000", Decimal::Comma), "1000000");
}

#[test]
fn results_hide_floating_point_noise() {
    assert_eq!(shown("0,1 + 0,2", Decimal::Comma), "0,3");
    assert_eq!(shown("0.3 - 0.1 - 0.2", Decimal::Point), "0");
    assert_eq!(shown("1 / 3", Decimal::Comma), "0,3333333333");
    assert_eq!(shown("2 - 5", Decimal::Comma), "-3");
    assert_eq!(shown("999999 * 999999", Decimal::Comma), "999998000001");
}
