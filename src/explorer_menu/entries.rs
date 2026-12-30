//! What the three entries look like in the registry. Pure: this only says
//! which keys and values there are to write.
//!
//! All paths are below the classes of the signed-in user. `*` is the
//! class of every file, and a key under its `shell` key is one entry in
//! the menu.

use super::command;
use crate::cli;
use crate::shelf::targets::Target;
use crate::strings::{Lang, Text};

/// The keys above the entries, top first. They are made when they are
/// missing, and only then are they ours to remove again.
pub(super) const PARENTS: [&str; 2] = ["*", r"*\shell"];

/// The key below an entry that holds its command.
const COMMAND: &str = "command";
/// The name of the value that holds the icon of an entry.
const ICON: &str = "Icon";
/// The name of the value that says what happens with several files, and
/// the model in which Explorer offers the entry for up to a hundred files
/// and runs the command once for each of them.
const MULTI_SELECT: (&str, &str) = ("MultiSelectModel", "Player");

/// One key and the text values written into it. The unnamed value has an
/// empty name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub key: String,
    pub values: Vec<(String, String)>,
}

/// The name of the key of an entry. The names start with the name of the
/// app: no other program has a reason to use them.
pub const fn verb(action: Target) -> &'static str {
    match action {
        Target::Keep => "Notch.Keep",
        Target::Convert => "Notch.Convert",
        Target::Phone => "Notch.Send",
    }
}

const fn title(action: Target) -> Text {
    match action {
        Target::Keep => Text::MenuKeep,
        Target::Convert => Text::MenuConvert,
        Target::Phone => Text::MenuToPhone,
    }
}

/// The key of an entry.
pub(super) fn verb_key(action: Target) -> String {
    format!(r"*\shell\{}", verb(action))
}

fn command_key(action: Target) -> String {
    format!(r"{}\{COMMAND}", verb_key(action))
}

/// Whether `key` is one that the entries are made of. Nothing else is
/// ever written to or removed.
pub(super) fn is_ours(key: &str) -> bool {
    Target::ALL
        .into_iter()
        .any(|action| key == verb_key(action) || key == command_key(action))
}

/// Everything the three entries are made of, in the order it is written:
/// each entry, then its command. `None` when `program` cannot be written
/// into a command.
pub(super) fn plan(program: &str, lang: Lang) -> Option<Vec<Entry>> {
    let mut entries = Vec::new();
    for action in Target::ALL {
        let command = command::for_entry(program, cli::option_for(action))?;
        let pair = |name: &str, text: &str| (name.to_owned(), text.to_owned());
        entries.push(Entry {
            key: verb_key(action),
            values: vec![
                pair("", title(action).get(lang)),
                pair(ICON, &command::icon(program)),
                pair(MULTI_SELECT.0, MULTI_SELECT.1),
            ],
        });
        entries.push(Entry {
            key: command_key(action),
            values: vec![pair("", &command)],
        });
    }
    Some(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: &str = r"C:\Program Files\Notch\notch.exe";

    fn entry(key: &str, values: &[(&str, &str)]) -> Entry {
        Entry {
            key: key.to_owned(),
            values: values
                .iter()
                .map(|(name, text)| ((*name).to_owned(), (*text).to_owned()))
                .collect(),
        }
    }

    #[test]
    fn the_plan_is_three_entries_each_with_its_command() {
        let icon = r"C:\Program Files\Notch\notch.exe,0";
        let plan = plan(HERE, Lang::Nl).unwrap();
        let expected = [
            entry(
                r"*\shell\Notch.Keep",
                &[
                    ("", "Vastmaken in Notch"),
                    ("Icon", icon),
                    ("MultiSelectModel", "Player"),
                ],
            ),
            entry(
                r"*\shell\Notch.Keep\command",
                &[("", r#""C:\Program Files\Notch\notch.exe" --keep "%1""#)],
            ),
            entry(
                r"*\shell\Notch.Convert",
                &[
                    ("", "Omzetten met Notch"),
                    ("Icon", icon),
                    ("MultiSelectModel", "Player"),
                ],
            ),
            entry(
                r"*\shell\Notch.Convert\command",
                &[("", r#""C:\Program Files\Notch\notch.exe" --convert "%1""#)],
            ),
            entry(
                r"*\shell\Notch.Send",
                &[
                    ("", "Naar je telefoon met Notch"),
                    ("Icon", icon),
                    ("MultiSelectModel", "Player"),
                ],
            ),
            entry(
                r"*\shell\Notch.Send\command",
                &[("", r#""C:\Program Files\Notch\notch.exe" --send "%1""#)],
            ),
        ];
        assert_eq!(plan, expected);
    }

    #[test]
    fn the_text_follows_the_language_and_nothing_else_does() {
        let (dutch, english) = (plan(HERE, Lang::Nl).unwrap(), plan(HERE, Lang::En).unwrap());
        let titles: Vec<&str> = english
            .iter()
            .step_by(2)
            .map(|entry| entry.values[0].1.as_str())
            .collect();
        assert_eq!(
            titles,
            [
                "Keep in Notch",
                "Convert with Notch",
                "Send to phone with Notch"
            ]
        );
        for (a, b) in dutch.iter().zip(&english) {
            assert_eq!(a.key, b.key);
            assert_eq!(a.values[1..], b.values[1..]);
        }
    }

    #[test]
    fn every_key_of_the_plan_is_ours_and_lies_below_the_parents() {
        for entry in plan(HERE, Lang::En).unwrap() {
            assert!(is_ours(&entry.key), "{}", entry.key);
            assert!(entry.key.starts_with(r"*\shell\Notch."), "{}", entry.key);
        }
        assert_eq!(PARENTS, ["*", r"*\shell"]);
    }

    #[test]
    fn no_other_key_is_ours() {
        for key in [
            "*",
            r"*\shell",
            r"*\shell\Notch.Keep\command\more",
            r"*\shell\Notch.Keep\DropTarget",
            r"*\shell\notch.keep",
            r"*\shell\Open with IntelliJ IDEA",
            r"Directory\shell\Notch.Keep",
            r"*\shell\Notch.Keep\..\Other",
            "",
        ] {
            assert!(!is_ours(key), "{key}");
        }
    }

    #[test]
    fn a_program_that_cannot_be_written_into_a_command_has_no_plan() {
        assert_eq!(plan(r"C:\100%\notch.exe", Lang::Nl), None);
        assert_eq!(plan("", Lang::Nl), None);
    }
}
