//! An open window, as far as call detection needs to know it.

use std::fmt;

/// The number Windows knows a window by. It means nothing by itself; the
/// host hands it back to the platform layer to bring that window in front.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WindowId(pub isize);

/// A visible top-level window.
#[derive(Clone, PartialEq, Eq)]
pub struct OpenWindow {
    pub id: WindowId,
    /// The program that owns it, as a file name or a full path.
    pub process: String,
    pub title: String,
    pub class: String,
}

// A title can hold the name of a document or of the person on the other
// side of a chat. It stays out of anything that formats a window.
impl fmt::Debug for OpenWindow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OpenWindow")
            .field("id", &self.id)
            .field("process", &self.process)
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_is_formatted_without_its_title() {
        let window = OpenWindow {
            id: WindowId(7),
            process: "chrome.exe".to_owned(),
            title: "Salary review - Google Chrome".to_owned(),
            class: "Chrome_WidgetWin_1".to_owned(),
        };
        let text = format!("{window:?}");
        assert!(text.contains("chrome.exe"));
        assert!(!text.contains("Salary"));
    }
}
