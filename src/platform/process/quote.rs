//! Command lines the way Windows programs take them apart.
//!
//! Windows hands a program one string, and the program's own runtime
//! splits it into arguments. Quoting has to undo that split exactly, or an
//! argument with a space or a quote in it arrives as something else.

use std::ffi::OsStr;
use std::iter::repeat_n;
use std::os::windows::ffi::OsStrExt;

const QUOTE: u16 = b'"' as u16;
const BACKSLASH: u16 = b'\\' as u16;
const SPACE: u16 = b' ' as u16;
/// What makes an argument need quotes: the characters that end one, and
/// the quote itself.
const SPECIAL: [u16; 5] = [SPACE, b'\t' as u16, b'\n' as u16, 0x0b, QUOTE];

/// The command line for `program` with `args`, which the child splits back
/// into exactly these strings.
///
/// `None` when it cannot be written down: a string with a zero character
/// would cut the line short, and a program name cannot hold a quote.
pub fn command_line<S: AsRef<str>>(program: &str, args: &[S]) -> Option<String> {
    let args: Vec<&OsStr> = args.iter().map(|arg| OsStr::new(arg.as_ref())).collect();
    let line = wide_command_line(OsStr::new(program), &args)?;
    // Text went in, so text comes out.
    String::from_utf16(&line).ok()
}

/// The same for names the way Windows keeps them, which need not be
/// text: a file name may hold half of a pair. In UTF-16, without a
/// closing zero.
pub fn wide_command_line<S: AsRef<OsStr>>(program: &OsStr, args: &[S]) -> Option<Vec<u16>> {
    let program: Vec<u16> = program.encode_wide().collect();
    if program.is_empty() || program.contains(&QUOTE) || program.contains(&0) {
        return None;
    }
    // The program name is read by simpler rules than the arguments: a
    // quote opens, the next quote closes, and a backslash means nothing.
    let mut line = vec![QUOTE];
    line.extend(program);
    line.push(QUOTE);
    for arg in args {
        let arg: Vec<u16> = arg.as_ref().encode_wide().collect();
        if arg.contains(&0) {
            return None;
        }
        line.push(SPACE);
        push_argument(&mut line, &arg);
    }
    Some(line)
}

/// One argument, quoted when it has to be.
fn push_argument(line: &mut Vec<u16>, arg: &[u16]) {
    let plain = !arg.is_empty() && !arg.iter().any(|unit| SPECIAL.contains(unit));
    if plain {
        line.extend(arg);
        return;
    }
    line.push(QUOTE);
    let mut backslashes = 0;
    for unit in arg {
        match *unit {
            BACKSLASH => backslashes += 1,
            QUOTE => {
                // Backslashes in front of a quote are read in pairs, so
                // each is doubled, and one more escapes the quote itself.
                line.extend(repeat_n(BACKSLASH, backslashes * 2 + 1));
                line.push(QUOTE);
                backslashes = 0;
            }
            other => {
                line.extend(repeat_n(BACKSLASH, backslashes));
                line.push(other);
                backslashes = 0;
            }
        }
    }
    // These end up in front of the closing quote, so they are doubled too.
    line.extend(repeat_n(BACKSLASH, backslashes * 2));
    line.push(QUOTE);
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;

    use super::*;

    /// The line for one argument, without the program in front.
    fn argument(arg: &str) -> String {
        let line = command_line("p", &[arg]).unwrap();
        line.strip_prefix("\"p\" ").unwrap().to_owned()
    }

    #[test]
    fn plain_arguments_stay_as_they_are() {
        assert_eq!(argument("-cf"), "-cf");
        assert_eq!(argument(r"C:\map\file.txt"), r"C:\map\file.txt");
        assert_eq!(argument(r"trailing\"), r"trailing\");
    }

    #[test]
    fn spaces_and_empty_arguments_get_quotes() {
        assert_eq!(argument(""), "\"\"");
        assert_eq!(argument("two words"), "\"two words\"");
        assert_eq!(argument("tab\there"), "\"tab\there\"");
    }

    #[test]
    fn quotes_are_escaped() {
        assert_eq!(argument(r#"say "hi""#), r#""say \"hi\"""#);
        assert_eq!(argument(r#"""#), r#""\"""#);
    }

    #[test]
    fn backslashes_double_only_in_front_of_a_quote() {
        assert_eq!(argument(r"C:\my map\file"), r#""C:\my map\file""#);
        assert_eq!(argument(r"C:\my map\"), r#""C:\my map\\""#);
        assert_eq!(argument(r#"a\"b"#), r#""a\\\"b""#);
        assert_eq!(argument(r#"a\\"b c"#), r#""a\\\\\"b c""#);
    }

    #[test]
    fn the_line_starts_with_the_quoted_program() {
        let line = command_line(r"C:\Windows\System32\tar.exe", &["-cf", "my file.zip"]);
        assert_eq!(
            line.as_deref(),
            Some(r#""C:\Windows\System32\tar.exe" -cf "my file.zip""#)
        );
        let none: [&str; 0] = [];
        assert_eq!(command_line("tool", &none).as_deref(), Some("\"tool\""));
    }

    #[test]
    fn a_line_that_cannot_be_written_is_refused() {
        assert_eq!(command_line("", &["a"]), None);
        assert_eq!(command_line("to\"ol", &["a"]), None);
        assert_eq!(command_line("to\0ol", &["a"]), None);
        assert_eq!(command_line("tool", &["a\0b"]), None);
    }

    #[test]
    fn names_that_are_not_unicode_pass_as_they_are() {
        // Half of a pair, which a file name on Windows may hold.
        let odd = OsString::from_wide(&[0x61, 0xd800, 0x62]);
        let line = wide_command_line(OsStr::new("p"), &[&odd]).unwrap();
        assert_eq!(line, [0x22, 0x70, 0x22, 0x20, 0x61, 0xd800, 0x62]);
    }
}
