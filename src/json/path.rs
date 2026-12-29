//! Looking up a value by a dotted path such as `items.0.name`.

use super::value::Value;

impl Value {
    /// Follows `path` down from this value. Each part between dots names a
    /// key of an object or a position in an array, counted from zero. The
    /// empty path is the value itself.
    ///
    /// A key that contains a dot cannot be reached this way.
    pub fn lookup(&self, path: &str) -> Option<&Self> {
        if path.is_empty() {
            return Some(self);
        }
        path.split('.')
            .try_fold(self, |value, part| value.step(part))
    }

    fn step(&self, part: &str) -> Option<&Self> {
        match self {
            Self::Object(object) => object.get(part),
            Self::Array(items) => items.get(position(part)?),
            _ => None,
        }
    }
}

/// Reads a position in an array. Only the plain decimal form counts, so
/// `01`, `+1` and `-0` name nothing.
fn position(part: &str) -> Option<usize> {
    let plain =
        part.bytes().all(|byte| byte.is_ascii_digit()) && (part == "0" || !part.starts_with('0'));
    if plain { part.parse().ok() } else { None }
}

#[cfg(test)]
mod tests {
    use crate::json::{Value, parse};

    fn document() -> Value {
        parse(
            r#"{
                "name": "weather",
                "current": {"temp": 18.5, "wind": {"speed": 12, "dir": "NW"}},
                "days": [
                    {"day": "ma", "max": 19},
                    {"day": "di", "max": 21, "hours": [14, 15, 16]}
                ],
                "0": "zero as a key",
                "": {"": "empty keys"},
                "none": null
            }"#,
        )
        .unwrap()
    }

    #[test]
    fn follows_keys_through_objects() {
        let document = document();
        assert_eq!(
            document.lookup("name").and_then(Value::as_str),
            Some("weather")
        );
        assert_eq!(
            document.lookup("current.temp").and_then(Value::as_f64),
            Some(18.5)
        );
        assert_eq!(
            document.lookup("current.wind.dir").and_then(Value::as_str),
            Some("NW")
        );
    }

    #[test]
    fn follows_positions_through_arrays() {
        let document = document();
        assert_eq!(
            document.lookup("days.0.day").and_then(Value::as_str),
            Some("ma")
        );
        assert_eq!(
            document.lookup("days.1.max").and_then(Value::as_i64),
            Some(21)
        );
        assert_eq!(
            document.lookup("days.1.hours.2").and_then(Value::as_i64),
            Some(16)
        );
    }

    #[test]
    fn the_empty_path_is_the_value_itself() {
        let document = document();
        assert_eq!(document.lookup(""), Some(&document));
    }

    #[test]
    fn a_path_can_end_on_any_kind_of_value() {
        let document = document();
        assert!(
            document
                .lookup("current.wind")
                .is_some_and(|v| v.as_object().is_some())
        );
        assert!(
            document
                .lookup("days")
                .is_some_and(|v| v.as_array().is_some())
        );
        assert_eq!(document.lookup("none"), Some(&Value::Null));
    }

    #[test]
    fn missing_keys_and_positions_give_nothing() {
        let document = document();
        assert_eq!(document.lookup("missing"), None);
        assert_eq!(document.lookup("current.rain"), None);
        assert_eq!(document.lookup("days.2"), None);
        assert_eq!(document.lookup("days.1.hours.3"), None);
    }

    #[test]
    fn a_path_cannot_pass_through_a_plain_value() {
        let document = document();
        assert_eq!(document.lookup("name.length"), None);
        assert_eq!(document.lookup("name.0"), None);
        assert_eq!(document.lookup("none.x"), None);
        assert_eq!(document.lookup("current.temp.0"), None);
    }

    #[test]
    fn only_plain_numbers_are_positions() {
        let document = document();
        for path in [
            "days.01", "days.+1", "days.-0", "days.1e0", "days.one", "days. 1", "days.",
        ] {
            assert_eq!(document.lookup(path), None, "{path}");
        }
        assert_eq!(document.lookup("days.99999999999999999999999999"), None);
    }

    #[test]
    fn a_number_is_a_key_when_the_value_is_an_object() {
        let document = document();
        assert_eq!(
            document.lookup("0").and_then(Value::as_str),
            Some("zero as a key")
        );
        assert_eq!(document.lookup("current.0"), None);
    }

    #[test]
    fn empty_parts_name_the_empty_key() {
        let document = document();
        assert_eq!(
            document.lookup(".").and_then(Value::as_str),
            Some("empty keys")
        );
        assert_eq!(document.lookup("current..temp"), None);
        assert_eq!(document.lookup("current."), None);
    }
}
