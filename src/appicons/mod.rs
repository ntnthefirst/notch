//! App tiles: the small square that shows which app something comes from.
//!
//! A media source, a notification, a call, something on the clipboard and
//! an app to open all show the same tile.

pub mod brand;
pub mod cache;
pub mod glyph;
pub mod gray;
pub mod system;

/// What is known about an app. Whoever shows a tile passes on the name it
/// got from Windows, as it got it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum AppIdentity {
    /// The program: the full path of its executable, or only its file
    /// name. Its own icon is found with a full path only.
    Program(String),
    /// The full path of a shortcut to the app.
    Shortcut(String),
    /// The app user model id, as notifications, media sessions and the
    /// Start menu carry it.
    AppId(String),
    /// The family name of the app's package.
    Family(String),
}
