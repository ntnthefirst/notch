//! The plain text in which the smart layer hands its memory to storage.
//!
//! The first line names the kind of data and the version of its layout.
//! Every further line is one record of tab-separated fields. Names in the
//! records come from [`super::app::name`], so they hold no tab or line break
//! and nothing needs escaping.

use crate::strings::{Lang, Text};

const SEPARATOR: char = '\t';

/// Why a text could not be read back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportError {
    /// The text is not an export of the expected kind.
    WrongKind,
    /// The text was written by a newer version of the app.
    Newer(u32),
    /// The line with this number, counted from one, makes no sense.
    BadLine(usize),
}

impl ImportError {
    /// A short sentence for the user.
    pub fn sentence(&self, lang: Lang) -> String {
        match self {
            Self::WrongKind => Text::ImportWrongKind.get(lang).to_owned(),
            Self::Newer(_) => Text::ImportNewer.get(lang).to_owned(),
            Self::BadLine(line) => format!("{} {line}.", Text::ImportBadLine.get(lang)),
        }
    }
}

/// Builds an export line by line.
pub struct Writer {
    text: String,
}

impl Writer {
    pub fn new(kind: &str, version: u32) -> Self {
        let mut writer = Self {
            text: String::new(),
        };
        writer.record(&[kind, &version.to_string()]);
        writer
    }

    pub fn record(&mut self, fields: &[&str]) {
        for (index, field) in fields.iter().enumerate() {
            if index > 0 {
                self.text.push(SEPARATOR);
            }
            self.text.push_str(field);
        }
        self.text.push('\n');
    }

    pub fn finish(self) -> String {
        self.text
    }
}

/// One line of an export, split into its fields.
pub struct Record<'a> {
    /// Line number, counted from one, for error reports.
    pub line: usize,
    pub fields: Vec<&'a str>,
}

/// Checks the first line of `text` and returns the records after it. Blank
/// lines are skipped, so a file that was edited by hand still loads.
pub fn read<'a>(
    text: &'a str,
    kind: &str,
    newest: u32,
) -> Result<impl Iterator<Item = Record<'a>>, ImportError> {
    let mut lines = text.lines().enumerate();
    let header = lines.next().map(|(_, line)| line).unwrap_or_default();
    let version = match header.split(SEPARATOR).collect::<Vec<_>>().as_slice() {
        [found, version] if *found == kind => version.parse::<u32>().ok(),
        _ => None,
    };
    match version {
        None | Some(0) => return Err(ImportError::WrongKind),
        Some(version) if version > newest => return Err(ImportError::Newer(version)),
        Some(_) => {}
    }
    Ok(lines
        .filter(|(_, line)| !line.trim().is_empty())
        .map(|(index, line)| Record {
            line: index + 1,
            fields: line.split(SEPARATOR).collect(),
        }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields(text: &str) -> Result<Vec<(usize, Vec<String>)>, ImportError> {
        Ok(read(text, "notch-test", 2)?
            .map(|record| {
                let fields = record.fields.iter().map(|field| (*field).to_owned());
                (record.line, fields.collect())
            })
            .collect())
    }

    #[test]
    fn what_was_written_reads_back() {
        let mut writer = Writer::new("notch-test", 2);
        writer.record(&["page", "explorer", "tray", "3000"]);
        writer.record(&["download", "", "2"]);
        let text = writer.finish();
        assert_eq!(
            text,
            "notch-test\t2\npage\texplorer\ttray\t3000\ndownload\t\t2\n"
        );
        let expected = vec![
            (2, vec!["page", "explorer", "tray", "3000"]),
            (3, vec!["download", "", "2"]),
        ];
        let read = fields(&text).unwrap();
        assert_eq!(read.len(), expected.len());
        for ((line, found), (wanted_line, wanted)) in read.iter().zip(&expected) {
            assert_eq!(line, wanted_line);
            assert_eq!(found, wanted);
        }
    }

    #[test]
    fn blank_lines_and_windows_line_ends_are_fine() {
        let read = fields("notch-test\t1\r\n\r\na\tb\r\n\r\n").unwrap();
        assert_eq!(read, vec![(3, vec!["a".to_owned(), "b".to_owned()])]);
    }

    #[test]
    fn other_text_is_the_wrong_kind() {
        for text in [
            "",
            "hello",
            "notch-other\t1\n",
            "notch-test\n",
            "notch-test\tone\n",
            "notch-test\t0\n",
            "notch-test\t1\textra\n",
        ] {
            assert_eq!(fields(text).err(), Some(ImportError::WrongKind), "{text:?}");
        }
    }

    #[test]
    fn a_newer_layout_is_refused_and_an_older_one_is_read() {
        assert_eq!(fields("notch-test\t3\n").err(), Some(ImportError::Newer(3)));
        assert_eq!(fields("notch-test\t1\n"), Ok(Vec::new()));
    }

    #[test]
    fn every_error_has_a_sentence_in_both_languages() {
        let errors = [
            ImportError::WrongKind,
            ImportError::Newer(9),
            ImportError::BadLine(4),
        ];
        for error in errors {
            for lang in Lang::ALL {
                assert!(!error.sentence(lang).trim().is_empty(), "{error:?}");
            }
        }
        assert!(ImportError::BadLine(4).sentence(Lang::En).ends_with(" 4."));
    }
}
