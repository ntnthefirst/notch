//! How the user wants notifications shown. Which apps are muted and
//! whether content is hidden; never anything a notification said.

use super::Stored;
use crate::json::{Object, Value};
use crate::theme::notifications::{APP_ID_MAX_CHARS, APP_NAME_MAX_CHARS, MUTED_MAX};

/// An app whose notifications are not shown: the key its notifications are
/// grouped under, and its name for the list of muted apps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MutedApp {
    pub key: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MutedApps(pub Vec<MutedApp>);

impl MutedApp {
    fn from_value(value: &Value) -> Option<Self> {
        let key = value.get("key")?.as_str()?;
        let name = value.get("name")?.as_str()?;
        let fits = !key.is_empty()
            && key.chars().count() <= APP_ID_MAX_CHARS
            && name.chars().count() <= APP_NAME_MAX_CHARS;
        fits.then(|| Self {
            key: key.to_owned(),
            name: name.to_owned(),
        })
    }

    fn to_value(&self) -> Value {
        let mut object = Object::new();
        object.insert("key", Value::from(self.key.as_str()));
        object.insert("name", Value::from(self.name.as_str()));
        Value::Object(object)
    }
}

impl Stored for MutedApps {
    fn from_json(value: &Value) -> Option<Self> {
        // One bad entry does not cost the whole list.
        let entries = value.as_array()?.iter().filter_map(MutedApp::from_value);
        Some(Self(entries.take(MUTED_MAX).collect()))
    }

    fn to_json(&self) -> Value {
        Value::Array(self.0.iter().map(MutedApp::to_value).collect())
    }
}

section! {
    /// How notifications are shown.
    Notifications, "notifications";
    /// Only the app and the number of its notifications show.
    HideContent => hide_content: bool = false;
    /// The apps that are muted.
    Muted => muted: MutedApps = MutedApps::default();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Document;

    #[test]
    fn muted_apps_are_kept_and_a_bad_entry_is_left_out() {
        let text = br#"{"notifications": {"hide_content": true, "muted": [
            {"key": "a.app", "name": "A"}, {"key": ""}, 7]}}"#;
        let read = Document::parse(text).unwrap();
        let settings = &read.settings().notifications;
        assert!(settings.hide_content);
        let kept = MutedApp {
            key: "a.app".to_owned(),
            name: "A".to_owned(),
        };
        assert_eq!(settings.muted.0, [kept]);
        let again = Document::parse(read.to_text().as_bytes()).unwrap();
        assert_eq!(again.settings(), read.settings());
    }
}
