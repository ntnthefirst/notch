//! Takes path data apart into commands, numbers and flags.

/// Takes commands, numbers and flags off the front of path data.
pub struct Reader<'a> {
    rest: &'a str,
}

impl<'a> Reader<'a> {
    pub fn new(text: &'a str) -> Self {
        Self { rest: text }
    }

    fn skip_separators(&mut self) {
        self.rest = self
            .rest
            .trim_start_matches(|c: char| c.is_ascii_whitespace() || c == ',');
    }

    pub fn command(&mut self) -> Result<Option<char>, String> {
        self.skip_separators();
        let Some(first) = self.rest.chars().next() else {
            return Ok(None);
        };
        if !first.is_ascii_alphabetic() {
            return Err(format!("expected a path command at: {}", self.rest));
        }
        self.rest = &self.rest[1..];
        Ok(Some(first))
    }

    pub fn at_number(&mut self) -> bool {
        self.skip_separators();
        self.rest
            .starts_with(|c: char| c.is_ascii_digit() || matches!(c, '-' | '+' | '.'))
    }

    pub fn number(&mut self) -> Result<f32, String> {
        self.skip_separators();
        let length = number_length(self.rest);
        let (text, rest) = self.rest.split_at(length);
        let value: f32 = text
            .parse()
            .map_err(|_| format!("expected a number at: {}", self.rest))?;
        if !value.is_finite() {
            return Err(format!("{text} is too large"));
        }
        self.rest = rest;
        Ok(value)
    }

    /// The flags of an arc are one digit each, and may stand right against
    /// what follows.
    pub fn flag(&mut self) -> Result<bool, String> {
        self.skip_separators();
        let flag = match self.rest.chars().next() {
            Some('0') => false,
            Some('1') => true,
            _ => return Err(format!("expected an arc flag at: {}", self.rest)),
        };
        self.rest = &self.rest[1..];
        Ok(flag)
    }
}

/// How many bytes at the front of `text` form one number: a sign, digits
/// with at most one point, and an exponent. Numbers may stand right
/// against each other, as in `.5.5` or `1-2`.
fn number_length(text: &str) -> usize {
    let bytes = text.as_bytes();
    let digits = |from: usize| {
        bytes
            .get(from..)
            .unwrap_or_default()
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .count()
    };
    let mut at = usize::from(matches!(bytes.first(), Some(b'-' | b'+')));
    at += digits(at);
    if bytes.get(at) == Some(&b'.') {
        at += 1 + digits(at + 1);
    }
    if matches!(bytes.get(at), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(bytes.get(at + 1), Some(b'-' | b'+')));
        let exponent = digits(at + 1 + sign);
        if exponent > 0 {
            at += 1 + sign + exponent;
        }
    }
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_and_numbers_come_off_the_front_in_turn() {
        let mut reader = Reader::new("  M 1.5,-2e1 z");
        assert_eq!(reader.command(), Ok(Some('M')));
        assert!(reader.at_number());
        assert_eq!(reader.number(), Ok(1.5));
        assert_eq!(reader.number(), Ok(-20.0));
        assert!(!reader.at_number());
        assert_eq!(reader.command(), Ok(Some('z')));
        assert_eq!(reader.command(), Ok(None));
    }

    #[test]
    fn numbers_end_where_the_next_one_starts() {
        let cases: [(&str, &[f32]); 6] = [
            (".5.5", &[0.5, 0.5]),
            ("1-2", &[1.0, -2.0]),
            ("0.3.4-5+6", &[0.3, 0.4, -5.0, 6.0]),
            ("1e2-3E-1", &[100.0, -0.3]),
            ("12 .5", &[12.0, 0.5]),
            // An `e` without digits after it is not an exponent.
            ("7e", &[7.0]),
        ];
        for (text, expected) in cases {
            let mut reader = Reader::new(text);
            let mut found = Vec::new();
            while reader.at_number() {
                found.push(reader.number().unwrap());
            }
            assert_eq!(found, expected, "{text}");
        }
    }

    #[test]
    fn flags_are_single_digits_that_may_touch_what_follows() {
        let mut reader = Reader::new("1012.5");
        assert_eq!(reader.flag(), Ok(true));
        assert_eq!(reader.flag(), Ok(false));
        assert_eq!(reader.number(), Ok(12.5));
        assert!(Reader::new("2").flag().is_err());
        assert!(Reader::new("").flag().is_err());
    }

    #[test]
    fn what_is_no_command_or_number_is_an_error() {
        assert!(Reader::new("5").command().is_err());
        assert!(Reader::new("#").command().is_err());
        assert!(Reader::new("x").number().is_err());
        assert!(Reader::new("-").number().is_err());
        assert!(Reader::new("").number().is_err());
        assert!(Reader::new("1e999").number().is_err());
    }
}
