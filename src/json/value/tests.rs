use super::*;

fn number(text: &str) -> Number {
    Number::from_checked(text)
}

#[test]
fn typed_access_only_answers_for_the_right_type() {
    let text = Value::from("hello");
    assert_eq!(text.as_str(), Some("hello"));
    assert_eq!(text.as_bool(), None);
    assert_eq!(text.as_i64(), None);
    assert!(text.as_array().is_none());
    assert!(text.as_object().is_none());
    assert!(!text.is_null());

    assert_eq!(Value::from(true).as_bool(), Some(true));
    assert_eq!(Value::from(true).as_str(), None);
    assert!(Value::Null.is_null());
    assert_eq!(
        Value::from(vec![Value::Null]).as_array(),
        Some(&[Value::Null][..])
    );
}

#[test]
fn get_reads_a_member_of_an_object_only() {
    let mut object = Object::new();
    object.insert("name", "notch");
    let value = Value::from(object);
    assert_eq!(value.get("name"), Some(&Value::from("notch")));
    assert_eq!(value.get("other"), None);
    assert_eq!(Value::from("name").get("name"), None);
}

#[test]
fn whole_numbers_convert_both_ways() {
    assert_eq!(Value::from(-7_i64).as_i64(), Some(-7));
    assert_eq!(Value::from(7_u32).as_u64(), Some(7));
    assert_eq!(Value::from(i64::MIN).as_i64(), Some(i64::MIN));
    assert_eq!(Value::from(u64::MAX).as_u64(), Some(u64::MAX));
    assert_eq!(Value::from(u64::MAX).as_i64(), None);
    assert_eq!(Value::from(-1_i32).as_u64(), None);
}

#[test]
fn whole_values_written_as_floats_count_as_whole() {
    assert_eq!(number("2.0").as_i64(), Some(2));
    assert_eq!(number("2e3").as_i64(), Some(2000));
    assert_eq!(number("-0").as_i64(), Some(0));
    assert_eq!(number("2.5").as_i64(), None);
    assert_eq!(number("-2.0").as_u64(), None);
    assert_eq!(number("1e300").as_i64(), None);
}

#[test]
fn floats_keep_their_value() {
    assert_eq!(number("0.1").as_f64(), Some(0.1));
    assert_eq!(number("-1.5e-3").as_f64(), Some(-0.0015));
    assert_eq!(
        number("12345678901234567890").as_f64(),
        Some(1.234_567_890_123_456_8e19)
    );
}

#[test]
fn numbers_too_large_for_a_float_keep_their_text() {
    let huge = number("1e400");
    assert_eq!(huge.as_f64(), None);
    assert_eq!(huge.as_i64(), None);
    assert_eq!(huge.as_str(), "1e400");
}

#[test]
fn floats_become_numbers_unless_they_are_not_finite() {
    assert_eq!(
        Number::from_f64(0.5).map(|n| n.as_str().to_owned()),
        Some("0.5".to_owned())
    );
    assert_eq!(Number::from_f64(3.0).and_then(|n| n.as_i64()), Some(3));
    assert_eq!(Number::from_f64(1e21).and_then(|n| n.as_f64()), Some(1e21));
    assert!(Number::from_f64(f64::NAN).is_none());
    assert!(Number::from_f64(f64::INFINITY).is_none());
    assert!(Number::from_f64(f64::NEG_INFINITY).is_none());
}

#[test]
fn numbers_are_equal_by_value_not_by_spelling() {
    assert_eq!(number("1"), number("1.0"));
    assert_eq!(number("100"), number("1e2"));
    assert_eq!(number("0"), number("-0"));
    assert_eq!(number("0.5"), number("5e-1"));
    assert_ne!(number("1"), number("2"));
    assert_ne!(number("0.1"), number("0.2"));
}

#[test]
fn large_integers_are_compared_exactly() {
    // A float cannot tell these two apart.
    assert_ne!(
        number("12345678901234567890"),
        number("12345678901234567891")
    );
    let long = "1234567890123456789012345678901234567890123";
    assert_eq!(number(long), number(long));
    assert_ne!(
        number(long),
        number("1234567890123456789012345678901234567890124")
    );
    // Numbers no float can hold are only equal to themselves.
    assert_eq!(number("1e400"), number("1e400"));
    assert_ne!(number("1e400"), number("1e401"));
}

#[test]
fn an_object_keeps_the_order_of_its_keys() {
    let mut object = Object::new();
    object.insert("zebra", 1_i64);
    object.insert("apple", 2_i64);
    object.insert("mango", 3_i64);
    assert_eq!(
        object.keys().collect::<Vec<_>>(),
        ["zebra", "apple", "mango"]
    );
    assert_eq!(object.len(), 3);
    assert!(!object.is_empty());
}

#[test]
fn setting_an_existing_key_keeps_its_place() {
    let mut object = Object::new();
    object.insert("first", 1_i64);
    object.insert("second", 2_i64);
    let old = object.insert("first", "changed");
    assert_eq!(old, Some(Value::from(1_i64)));
    assert_eq!(object.keys().collect::<Vec<_>>(), ["first", "second"]);
    assert_eq!(object.get("first"), Some(&Value::from("changed")));
}

#[test]
fn removing_a_key_keeps_the_order_of_the_rest() {
    let mut object = Object::new();
    for key in ["a", "b", "c"] {
        object.insert(key, true);
    }
    assert_eq!(object.remove("b"), Some(Value::from(true)));
    assert_eq!(object.remove("b"), None);
    assert_eq!(object.keys().collect::<Vec<_>>(), ["a", "c"]);
    assert!(!object.contains_key("b"));
}

#[test]
fn get_or_insert_adds_only_what_is_missing() {
    let mut object = Object::new();
    object.insert("kept", "old");

    let (value, created) = object.get_or_insert_with("kept", || Value::from("new"));
    assert_eq!((value.as_str(), created), (Some("old"), false));

    let (value, created) = object.get_or_insert_with("added", || Value::from("new"));
    assert_eq!((value.as_str(), created), (Some("new"), true));
    assert_eq!(object.keys().collect::<Vec<_>>(), ["kept", "added"]);
}

#[test]
fn get_mut_changes_a_value_in_place() {
    let mut object = Object::new();
    object.insert("count", 1_i64);
    if let Some(value) = object.get_mut("count") {
        *value = Value::from(2_i64);
    }
    assert_eq!(object.get("count"), Some(&Value::from(2_i64)));
    assert!(object.get_mut("missing").is_none());
}

#[test]
fn objects_are_equal_whatever_the_order_of_their_keys() {
    let mut left = Object::new();
    left.insert("a", 1_i64);
    left.insert("b", 2_i64);
    let mut right = Object::new();
    right.insert("b", 2_i64);
    right.insert("a", 1_i64);
    assert_eq!(left, right);

    right.insert("c", 3_i64);
    assert_ne!(left, right);
    left.insert("c", 4_i64);
    assert_ne!(left, right);
}

#[test]
fn arrays_are_only_equal_in_the_same_order() {
    let forward = Value::from(vec![Value::from(1_i64), Value::from(2_i64)]);
    let backward = Value::from(vec![Value::from(2_i64), Value::from(1_i64)]);
    assert_ne!(forward, backward);
}
