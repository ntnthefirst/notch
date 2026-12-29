//! A note as a file: a few lines about the note, an empty line, and then
//! its text exactly as it was typed.
//!
//! ```text
//! notch-note 1
//! created: 2026-12-29T13:30:12.345Z
//! edited: 2026-12-30T08:02:51.007Z
//! pinned: no
//!
//! Boodschappen
//! [ ] melk
//! ```
//!
//! The file opens in any editor and shows plainly what was written.
//! Reading is forgiving where that is safe: Windows line ends in the
//! header, a byte order mark, and lines that a later version may add are
//! all fine, and only the first two lines are required. Anything else
//! makes the file damaged, and a damaged file is left alone.

use std::fmt;

use super::stamp;

const MAGIC: &str = "notch-note";
const VERSION: u32 = 1;
/// What some editors put in front of a text file.
const BYTE_ORDER_MARK: char = '\u{feff}';
const YES: &str = "yes";
const NO: &str = "no";

/// What the file of a note says.
pub(super) struct Content {
    pub created_ms: u64,
    pub edited_ms: u64,
    pub pinned: bool,
    pub text: String,
}

/// Why a file is not read as a note. This never says what the file holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Damage {
    /// The file holds nothing: its name was taken, and then the note was
    /// never written.
    Empty,
    /// The file is not text.
    NotText,
    /// The file does not start the way the file of a note does.
    NoHeader,
    /// A later version of the app wrote the file, in a format with this
    /// number. Guessing at it could lose what it holds.
    Newer(u32),
    /// This line of the header, counted from one, is not understood.
    BadLine(usize),
    /// The header does not say when the note was made.
    NoDate,
}

impl fmt::Display for Damage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("the file is empty"),
            Self::NotText => f.write_str("the file is not text"),
            Self::NoHeader => f.write_str("the file does not start as a note does"),
            Self::Newer(version) => {
                write!(f, "the file is in format {version}, from a later version")
            }
            Self::BadLine(line) => write!(f, "line {line} of the file is not understood"),
            Self::NoDate => f.write_str("the file does not say when the note was made"),
        }
    }
}

pub(super) fn encode(created_ms: u64, edited_ms: u64, pinned: bool, text: &str) -> Vec<u8> {
    format!(
        "{MAGIC} {VERSION}\ncreated: {}\nedited: {}\npinned: {}\n\n{text}",
        stamp::format(created_ms),
        stamp::format(edited_ms),
        if pinned { YES } else { NO },
    )
    .into_bytes()
}

pub(super) fn parse(bytes: &[u8]) -> Result<Content, Damage> {
    if bytes.is_empty() {
        return Err(Damage::Empty);
    }
    let all = std::str::from_utf8(bytes).map_err(|_| Damage::NotText)?;
    let mut rest = all.strip_prefix(BYTE_ORDER_MARK).unwrap_or(all);
    check_first_line(take_line(&mut rest))?;

    let (mut created, mut edited, mut pinned) = (None, None, false);
    let mut number = 1;
    // The header ends at the first empty line, or with the file when the
    // note has no text.
    while !rest.is_empty() {
        let line = take_line(&mut rest);
        number += 1;
        if line.is_empty() {
            break;
        }
        let bad = Damage::BadLine(number);
        let (key, value) = line.split_once(':').ok_or(bad)?;
        let value = value.trim();
        match key.trim() {
            "created" => created = Some(stamp::parse(value).ok_or(bad)?),
            "edited" => edited = Some(stamp::parse(value).ok_or(bad)?),
            "pinned" => pinned = yes_or_no(value).ok_or(bad)?,
            // What a later version adds and this one can do without.
            _ => {}
        }
    }
    let created_ms = created.ok_or(Damage::NoDate)?;
    Ok(Content {
        created_ms,
        edited_ms: edited.unwrap_or(created_ms),
        pinned,
        text: rest.to_owned(),
    })
}

/// Takes the first line off `rest`, without its line end.
fn take_line<'a>(rest: &mut &'a str) -> &'a str {
    let (line, after) = rest.split_once('\n').unwrap_or((rest, ""));
    *rest = after;
    line.strip_suffix('\r').unwrap_or(line)
}

fn check_first_line(line: &str) -> Result<(), Damage> {
    let version = line
        .strip_prefix(MAGIC)
        .and_then(|rest| rest.strip_prefix(' '))
        .and_then(|number| number.trim_end().parse::<u32>().ok())
        .ok_or(Damage::NoHeader)?;
    match version {
        0 => Err(Damage::NoHeader),
        VERSION => Ok(()),
        newer => Err(Damage::Newer(newer)),
    }
}

fn yes_or_no(value: &str) -> Option<bool> {
    match value {
        YES => Some(true),
        NO => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MADE: u64 = 1_800_000_000_000;
    const CHANGED: u64 = 1_800_000_060_007;

    fn read(file: &str) -> Option<(u64, u64, bool, String)> {
        let content = parse(file.as_bytes()).ok()?;
        Some((
            content.created_ms,
            content.edited_ms,
            content.pinned,
            content.text,
        ))
    }

    fn damage(file: &[u8]) -> Option<Damage> {
        parse(file).err()
    }

    #[test]
    fn a_note_is_written_as_a_tiny_header_and_its_text() {
        let file = encode(MADE, CHANGED, true, "Boodschappen\n[ ] melk");
        assert_eq!(
            String::from_utf8(file).unwrap(),
            "notch-note 1\n\
             created: 2027-01-15T08:00:00.000Z\n\
             edited: 2027-01-15T08:01:00.007Z\n\
             pinned: yes\n\
             \n\
             Boodschappen\n[ ] melk"
        );
    }

    #[test]
    fn any_text_reads_back_exactly() {
        let texts = [
            "",
            "een regel",
            "\n\nbegint met lege regels\n\n\neindigt ook zo\n\n",
            "Windows\r\nregels\r\n",
            "  inspringen en spaties aan het eind  \t",
            "created: nee\npinned: yes\n\nnotch-note 1",
            "Cre\u{300}me bru\u{302}le\u{301}e, caf\u{e9}, \u{133}sje",
            "\u{feff}teken vooraan",
            "nul\0 en bel\u{7}",
        ];
        for text in texts {
            for pinned in [false, true] {
                let file = encode(MADE, CHANGED, pinned, text);
                let content = parse(&file).ok().unwrap();
                assert_eq!(content.text, text);
                assert_eq!(content.pinned, pinned);
                assert_eq!((content.created_ms, content.edited_ms), (MADE, CHANGED));
            }
        }
    }

    #[test]
    fn a_file_that_went_through_another_editor_is_still_read() {
        let expected = Some((MADE, CHANGED, false, "tekst\r\nmeer".to_owned()));
        let windows = "\u{feff}notch-note 1\r\ncreated: 2027-01-15T08:00:00.000Z\r\n\
                       edited: 2027-01-15T08:01:00.007Z\r\npinned: no\r\n\r\ntekst\r\nmeer";
        assert_eq!(read(windows), expected);
        // Typed by hand: other spacing, another order, and no more than
        // is needed.
        let spaced = "notch-note 1 \nedited:2027-01-15T08:01:00.007Z\n  \
                      created :  2027-01-15T08:00:00Z  \n\ntekst\r\nmeer";
        assert_eq!(read(spaced), expected);
        let short = "notch-note 1\ncreated: 2027-01-15T08:00:00.000Z\n\nx";
        assert_eq!(read(short), Some((MADE, MADE, false, "x".to_owned())));
    }

    #[test]
    fn a_header_without_text_is_a_note_without_text() {
        let header = "notch-note 1\ncreated: 2027-01-15T08:00:00.000Z";
        for file in [
            header.to_owned(),
            format!("{header}\n"),
            format!("{header}\n\n"),
            format!("{header}\r\n\r\n"),
        ] {
            assert_eq!(read(&file), Some((MADE, MADE, false, String::new())));
        }
        assert_eq!(
            read(&format!("{header}\n\n\n")),
            Some((MADE, MADE, false, "\n".to_owned()))
        );
    }

    #[test]
    fn lines_of_a_later_version_are_passed_over() {
        let file = "notch-note 1\ncolour: blue\ncreated: 2027-01-15T08:00:00.000Z\n\
                    reminder: 2027-02-01T09:00:00.000Z\n\ntekst";
        assert_eq!(read(file), Some((MADE, MADE, false, "tekst".to_owned())));
    }

    #[test]
    fn what_is_not_a_note_is_damaged_and_says_why() {
        let date = "created: 2027-01-15T08:00:00.000Z";
        let cases: [(&[u8], Damage); 14] = [
            (b"", Damage::Empty),
            (b"\xff\xfe\x00n\x00o", Damage::NotText),
            (
                b"notch-note 1\ncreated: 2027-01-15T08:00:00.000Z\n\n\xc3",
                Damage::NotText,
            ),
            (b"Gewoon een tekstbestand", Damage::NoHeader),
            (b"\n", Damage::NoHeader),
            (b"notch-note", Damage::NoHeader),
            (b"notch-note een", Damage::NoHeader),
            (b"notch-note 0", Damage::NoHeader),
            (b"notch-notes 1", Damage::NoHeader),
            (b" notch-note 1", Damage::NoHeader),
            (b"notch-note 2\nanything", Damage::Newer(2)),
            (b"notch-note 1\n\ntekst zonder datum", Damage::NoDate),
            (b"notch-note 1\npinned: yes", Damage::NoDate),
            (b"notch-note 1\ntekst zonder lege regel", Damage::BadLine(2)),
        ];
        for (file, expected) in cases {
            assert_eq!(damage(file), Some(expected));
        }
        let lines = [
            ("created: morgen", 2),
            ("created: 2027-02-30T08:00:00.000Z", 2),
            ("pinned: ja", 3),
            ("pinned:", 3),
            ("edited: ", 3),
            ("geen dubbele punt", 3),
        ];
        for (line, number) in lines {
            let file = if number == 2 {
                format!("notch-note 1\n{line}\n\nx")
            } else {
                format!("notch-note 1\n{date}\n{line}\n\nx")
            };
            assert_eq!(damage(file.as_bytes()), Some(Damage::BadLine(number)));
        }
    }

    #[test]
    fn a_reason_never_repeats_what_the_file_holds() {
        let file = b"notch-note 1\ncreated: 2027-01-15T08:00:00.000Z\ngeheim wachtwoord\n\nx";
        let reason = damage(file).unwrap();
        assert_eq!(reason, Damage::BadLine(3));
        for shown in [reason.to_string(), format!("{reason:?}")] {
            assert!(!shown.contains("geheim"), "{shown}");
        }
        assert_eq!(reason.to_string(), "line 3 of the file is not understood");
        assert_eq!(
            Damage::Newer(7).to_string(),
            "the file is in format 7, from a later version"
        );
    }
}
