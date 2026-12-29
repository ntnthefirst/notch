//! A notification as Windows hands it over.
//!
//! It lives in memory only. What it says is wrapped in [`Content`], which
//! cannot be formatted, so it cannot end up in a log or an error message
//! by accident.

use std::fmt;

use crate::theme::notifications as limits;

/// What a notification says: its title or its body.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Content(String);

impl Content {
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// The words, for drawing them. Never pass them to a log.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn clip(&mut self, max_chars: usize) {
        clip(&mut self.0, max_chars);
    }
}

impl fmt::Debug for Content {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Content(..)")
    }
}

/// One notification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notification {
    /// The number Windows knows it by.
    pub id: u64,
    /// The app user model id of the app that sent it. Empty when unknown.
    pub app_id: String,
    /// The name of that app as Windows shows it.
    pub app_name: String,
    pub title: Content,
    pub body: Content,
    /// When it arrived, in Unix milliseconds.
    pub arrived_unix_ms: u64,
}

impl Notification {
    /// Cuts every text to the longest that is kept.
    pub(super) fn clip(&mut self) {
        clip(&mut self.app_id, limits::APP_ID_MAX_CHARS);
        clip(&mut self.app_name, limits::APP_NAME_MAX_CHARS);
        self.title.clip(limits::TITLE_MAX_CHARS);
        self.body.clip(limits::BODY_MAX_CHARS);
    }

    /// Forgets what it says.
    pub(super) fn wipe(&mut self) {
        self.title = Content::default();
        self.body = Content::default();
    }
}

/// The name under which the notifications of one app are grouped and
/// muted: its app id, or its name when Windows gave no id. Case does not
/// matter.
pub fn app_key(app_id: &str, app_name: &str) -> String {
    let id = app_id.trim();
    let chosen = if id.is_empty() { app_name.trim() } else { id };
    chosen.to_lowercase()
}

fn clip(text: &mut String, max_chars: usize) {
    if let Some((cut, _)) = text.char_indices().nth(max_chars) {
        text.truncate(cut);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note() -> Notification {
        Notification {
            id: 7,
            app_id: "com.squirrel.Discord.Discord".to_owned(),
            app_name: "Discord".to_owned(),
            title: Content::new("Robin"),
            body: Content::new("See you at eight"),
            arrived_unix_ms: 1_000,
        }
    }

    #[test]
    fn what_a_notification_says_is_never_formatted() {
        let text = format!("{:?}", note());
        assert!(text.contains("Discord"));
        assert!(!text.contains("Robin"));
        assert!(!text.contains("eight"));
        assert_eq!(format!("{:?}", Content::new("secret")), "Content(..)");
    }

    #[test]
    fn long_texts_are_cut_on_a_character() {
        let mut long = note();
        long.title = Content::new("\u{e9}".repeat(limits::TITLE_MAX_CHARS + 30));
        long.body = Content::new("b".repeat(limits::BODY_MAX_CHARS + 1));
        long.app_name = "n".repeat(limits::APP_NAME_MAX_CHARS * 2);
        long.app_id = "i".repeat(limits::APP_ID_MAX_CHARS + 5);
        long.clip();
        assert_eq!(long.title.as_str().chars().count(), limits::TITLE_MAX_CHARS);
        assert_eq!(long.body.as_str().len(), limits::BODY_MAX_CHARS);
        assert_eq!(long.app_name.len(), limits::APP_NAME_MAX_CHARS);
        assert_eq!(long.app_id.len(), limits::APP_ID_MAX_CHARS);

        let mut short = note();
        short.clip();
        assert_eq!(short, note());
    }

    #[test]
    fn a_wiped_notification_keeps_only_its_app_and_time() {
        let mut wiped = note();
        wiped.wipe();
        assert!(wiped.title.is_empty());
        assert!(wiped.body.is_empty());
        assert_eq!(wiped.app_name, "Discord");
        assert_eq!(wiped.arrived_unix_ms, 1_000);
    }

    #[test]
    fn apps_are_keyed_by_id_and_else_by_name() {
        assert_eq!(app_key("Microsoft.Outlook", "Outlook"), "microsoft.outlook");
        assert_eq!(app_key(" MICROSOFT.Outlook ", "Mail"), "microsoft.outlook");
        assert_eq!(app_key("", "WhatsApp"), "whatsapp");
        assert_eq!(app_key("  ", " WhatsApp "), "whatsapp");
        assert_eq!(app_key("", ""), "");
    }
}
