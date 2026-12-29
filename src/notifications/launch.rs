//! Opening the app a notification came from.
//!
//! Windows names the sender of a notification by its app user model id.
//! The shell keeps every installed app, packaged or not, in one folder
//! under that same id, so the id is enough to find the app and open it
//! the way the Start menu does.

use crate::strings::{Lang, Text};
use crate::theme::notifications as limits;

/// The folder of the shell that holds every installed app.
const APPS_FOLDER: &str = "shell:AppsFolder";

/// Why an app could not be opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenError {
    /// Windows knows no app by this id.
    NotFound,
    /// The app is there but did not start. Holds the code Windows gave.
    Failed(i32),
}

impl OpenError {
    /// A short sentence for the user.
    pub fn sentence(&self, lang: Lang) -> String {
        match self {
            Self::NotFound => Text::AppNotFound.get(lang).to_owned(),
            Self::Failed(code) => format!("{} ({code:#010x})", Text::AppOpenFailed.get(lang)),
        }
    }
}

/// The name by which the shell finds the app with this id. `None` for
/// something that cannot be an id: empty, too long, or holding characters
/// or path steps that no id holds.
pub fn shell_name(app_id: &str) -> Option<String> {
    let id = app_id.trim();
    let usable = !id.is_empty()
        && id.chars().count() <= limits::APP_ID_MAX_CHARS
        && !id.chars().any(|c| c.is_control() || c == '"')
        // Ids of programs without a package can be paths, with
        // backslashes. None of them climbs out of a folder.
        && !id.split(['\\', '/']).any(|step| step == "..");
    usable.then(|| format!("{APPS_FOLDER}\\{id}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_of_every_kind_get_a_shell_name() {
        let cases = [
            (
                "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App",
                r"shell:AppsFolder\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App",
            ),
            (
                "com.squirrel.Discord.Discord",
                r"shell:AppsFolder\com.squirrel.Discord.Discord",
            ),
            (
                r"{6D809377-6AF0-444B-8957-A3773F02200E}\Some App\app.exe",
                r"shell:AppsFolder\{6D809377-6AF0-444B-8957-A3773F02200E}\Some App\app.exe",
            ),
            ("  Chrome  ", r"shell:AppsFolder\Chrome"),
        ];
        for (id, expected) in cases {
            assert_eq!(shell_name(id).as_deref(), Some(expected), "{id:?}");
        }
    }

    #[test]
    fn what_cannot_be_an_id_gets_none() {
        let too_long = "x".repeat(limits::APP_ID_MAX_CHARS + 1);
        let cases = [
            "",
            "   ",
            "two\nlines",
            "tab\tbed",
            "say \"cheese\"",
            r"..\..\Windows\System32\cmd.exe",
            r"App\..\Other",
            "App/../Other",
            too_long.as_str(),
        ];
        for id in cases {
            assert_eq!(shell_name(id), None, "{id:?}");
        }
        assert!(shell_name(&"x".repeat(limits::APP_ID_MAX_CHARS)).is_some());
    }

    #[test]
    fn every_failure_has_a_sentence_in_both_languages() {
        for lang in Lang::ALL {
            assert!(!OpenError::NotFound.sentence(lang).is_empty());
            let failed = OpenError::Failed(-2_147_024_891).sentence(lang);
            assert!(failed.ends_with("(0x80070005)"), "{failed}");
        }
    }
}
