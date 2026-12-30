//! Version, licence, what is from others and that nothing checks for
//! updates.

use super::super::block::{Block, Control, Line};
use super::Cx;
use crate::strings::Text;
use crate::ui::Id;

const ABOUT: Id = Id::new("settings.about");

/// The copyright line of the licence that ships with the code.
fn copyright() -> &'static str {
    let mut lines = include_str!("../../../LICENSE").lines();
    lines
        .find(|line| line.starts_with("Copyright"))
        .unwrap_or_default()
}

pub(super) fn blocks(cx: &Cx<'_>) -> Vec<Block> {
    let value = |name: &str, title: Text, words: &str| -> Block {
        Line::new(ABOUT.child(name), cx.say(title))
            .control(Control::Value(words.to_owned()))
            .into()
    };
    vec![
        value("version", Text::PrefsVersion, env!("CARGO_PKG_VERSION")),
        Line::new(ABOUT.child("licence"), cx.say(Text::PrefsLicence))
            .note(format!("MIT. {}", copyright()))
            .into(),
        Line::new(ABOUT.child("updates"), cx.say(Text::PrefsUpdates))
            .note(cx.say(Text::PrefsNoUpdates))
            .into(),
        cx.head(Text::PrefsThirdParty),
        Line::new(ABOUT.child("weather"), "Open-Meteo")
            .note(cx.say(Text::PrefsThirdWeather))
            .into(),
        Line::new(ABOUT.child("icons"), "Simple Icons")
            .note(cx.say(Text::PrefsThirdIcons))
            .into(),
        Line::new(ABOUT.child("rust"), "windows-rs")
            .note(cx.say(Text::PrefsThirdRust))
            .into(),
    ]
}
