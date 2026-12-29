//! The parameters of a widget.

/// The parameters of a widget: the few values, such as a place or a
/// repository, that make one widget file fit many uses.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Params(Vec<(String, String)>);

impl Params {
    pub const fn new() -> Self {
        Self(Vec::new())
    }

    /// Adds a parameter. Gives back `false`, and changes nothing, when the
    /// name is taken.
    pub fn add(&mut self, name: &str, value: &str) -> bool {
        if self.get(name).is_some() {
            return false;
        }
        self.0.push((name.to_owned(), value.to_owned()));
        true
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.0
            .iter()
            .find_map(|(key, value)| (key == name).then_some(value.as_str()))
    }

    /// The parameters in the order of the file.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_used_once() {
        let mut params = Params::new();
        assert!(params.is_empty());
        assert!(params.add("place", "Gent"));
        assert!(!params.add("place", "Brugge"));
        assert!(params.add("repo", "notch"));
        assert_eq!(params.get("place"), Some("Gent"));
        assert_eq!(params.get("other"), None);
        assert_eq!(params.len(), 2);
        let listed: Vec<_> = params.iter().collect();
        assert_eq!(listed, [("place", "Gent"), ("repo", "notch")]);
    }
}
