//! Going to an app: which of the open windows is its window, and whether
//! there is a way to it at all.
//!
//! Pure. Bringing a window in front and starting an app are for the caller.

use std::fmt;

use crate::calls::{OpenWindow, WindowId};
use crate::media::source;
use crate::notifications::launch::shell_name;
use crate::smart::app;

/// The program that owns the windows of most packaged apps.
const FRAME_HOST: &str = "applicationframehost";

/// An app to go to.
#[derive(Clone, PartialEq, Eq)]
pub struct AppTarget {
    /// An app user model id, or the file name or path of a program.
    pub app_id: String,
    /// What its window should mention, such as the song that plays. Empty
    /// when any window of the app will do.
    pub title: String,
}

impl AppTarget {
    pub fn new(app_id: &str) -> Self {
        Self::titled(app_id, "")
    }

    pub fn titled(app_id: &str, title: &str) -> Self {
        Self {
            app_id: app_id.to_owned(),
            title: title.to_owned(),
        }
    }
}

/// Leaves both out: a path holds a folder of the user, a title what they
/// are busy with.
impl fmt::Debug for AppTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AppTarget(..)")
    }
}

/// Whether Windows can start the app from this id alone. The bare file
/// name of a program is not enough for that.
pub fn openable(app_id: &str) -> bool {
    let id = app_id.trim();
    // Desktop apps can have ids such as `{folder}\app.exe`, which the
    // Start menu knows.
    let listed = id.starts_with('{') || id.contains('!');
    let is_program = id.to_ascii_lowercase().ends_with(".exe");
    (listed || !is_program) && shell_name(id).is_some()
}

/// The names, as [`app::key`] writes them, that the program of the app
/// can go by.
fn programs(app_id: &str) -> Vec<String> {
    if let Some(program) = source::program(app_id) {
        return vec![program.to_owned()];
    }
    // A package: `Publisher.Name_code!Entry`.
    let package = app_id.split_once('!').map(|(package, _)| package);
    let id = package.map_or(app_id, |package| {
        package.split('_').next().unwrap_or(package)
    });
    let Some(whole) = app::key(id) else {
        return Vec::new();
    };
    // `com.squirrel.slack.slack` and `Publisher.Name` end in the name.
    let last = whole.rsplit('.').next().filter(|last| *last != whole);
    let last = last.map(str::to_owned);
    std::iter::once(whole).chain(last).collect()
}

/// The window to go to among `windows`, which come front to back: one of
/// the app whose title mentions the target's, or else its front one.
pub fn window(target: &AppTarget, windows: &[OpenWindow]) -> Option<WindowId> {
    let programs = programs(&target.app_id);
    let name = source::name(&target.app_id).to_lowercase();
    let title = target.title.to_lowercase();
    let mut own = windows.iter().filter(|window| {
        // A window without a title is a part of the app, not its face.
        let shown = window.title.trim().to_lowercase();
        let Some(program) = app::key(&window.process).filter(|_| !shown.is_empty()) else {
            return false;
        };
        programs.contains(&program) || (program == FRAME_HOST && shown == name)
    });
    let mut first = None;
    let titled = own.find(|window| {
        first = first.or(Some(window.id));
        !title.is_empty() && window.title.to_lowercase().contains(&title)
    });
    titled.map(|window| window.id).or(first)
}

/// Whether there is a way to the app now. Without one its icon is not a
/// button.
pub fn reachable(app_id: &str, windows: &[OpenWindow]) -> bool {
    openable(app_id) || window(&AppTarget::new(app_id), windows).is_some()
}

#[cfg(test)]
mod tests;
