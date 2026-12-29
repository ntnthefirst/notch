//! Windows command lines. Pure: arguments in, one line of text out.
//!
//! A Windows process is not handed a list of arguments. It gets a single
//! string and splits that itself, by the rules of the C runtime, which the
//! start-up code of Rust programs follows too. An argument with a space, a
//! quote or a trailing backslash only arrives whole when it is quoted by
//! those same rules.

use std::ffi::OsStr;
use std::iter::repeat_n;
use std::os::windows::ffi::OsStrExt;

const QUOTE: u16 = b'"' as u16;
const BACKSLASH: u16 = b'\\' as u16;
const SPACE: u16 = b' ' as u16;
const TAB: u16 = b'\t' as u16;

/// The command line that makes `program` see exactly `args`, in UTF-16 and
/// without a terminator.
pub fn command_line<A: AsRef<OsStr>>(program: &OsStr, args: &[A]) -> Vec<u16> {
    let mut line = Vec::new();
    // The program name is split by simpler rules: it ends at the next
    // quote and nothing in it can be escaped. A path cannot hold a quote,
    // so wrapping it in quotes is always right.
    line.push(QUOTE);
    line.extend(program.encode_wide());
    line.push(QUOTE);
    for arg in args {
        line.push(SPACE);
        append_argument(&mut line, arg.as_ref());
    }
    line
}

fn append_argument(line: &mut Vec<u16>, arg: &OsStr) {
    let units: Vec<u16> = arg.encode_wide().collect();
    let plain = !units.is_empty()
        && !units
            .iter()
            .any(|unit| matches!(*unit, SPACE | TAB | QUOTE));
    if plain {
        line.extend(units);
        return;
    }

    line.push(QUOTE);
    let mut backslashes = 0;
    for unit in units {
        if unit == BACKSLASH {
            backslashes += 1;
        } else {
            if unit == QUOTE {
                // Backslashes right before a quote count as escapes. Each
                // one is doubled to stay a backslash, and one more escapes
                // the quote itself.
                line.extend(repeat_n(BACKSLASH, backslashes + 1));
            }
            backslashes = 0;
        }
        line.push(unit);
    }
    // The same goes for backslashes right before the closing quote.
    line.extend(repeat_n(BACKSLASH, backslashes));
    line.push(QUOTE);
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::UI::Shell::CommandLineToArgvW;
    use windows::core::PCWSTR;

    use super::*;

    fn line(program: &str, args: &[&str]) -> String {
        String::from_utf16(&command_line(OsStr::new(program), args)).unwrap()
    }

    /// Splits a command line the way Windows does.
    fn split(line: &[u16]) -> Vec<String> {
        let mut terminated = line.to_vec();
        terminated.push(0);
        let mut count = 0;
        // SAFETY: the line is null-terminated and outlives the call, and
        // `count` is valid for the write.
        let parts = unsafe { CommandLineToArgvW(PCWSTR(terminated.as_ptr()), &mut count) };
        assert!(!parts.is_null());
        let split = (0..count as usize)
            // SAFETY: on success the call returns `count` pointers to
            // null-terminated strings, valid until the block is freed.
            .map(|index| unsafe { (*parts.add(index)).to_string() }.unwrap())
            .collect();
        // SAFETY: the block came from CommandLineToArgvW, which asks for
        // it to be freed this way, and it is not used afterwards.
        unsafe { LocalFree(HLOCAL(parts.cast())) };
        split
    }

    #[test]
    fn plain_arguments_are_left_as_they_are() {
        assert_eq!(
            line("notch.exe", &["--render", "out"]),
            r#""notch.exe" --render out"#
        );
        assert_eq!(line("notch.exe", &[]), r#""notch.exe""#);
    }

    #[test]
    fn arguments_with_spaces_or_tabs_are_quoted() {
        assert_eq!(line("p", &["a b"]), r#""p" "a b""#);
        assert_eq!(line("p", &["a\tb"]), "\"p\" \"a\tb\"");
    }

    #[test]
    fn an_empty_argument_stays_an_argument() {
        assert_eq!(line("p", &["", "x"]), r#""p" "" x"#);
    }

    #[test]
    fn quotes_are_escaped() {
        assert_eq!(line("p", &[r#"say "hi""#]), r#""p" "say \"hi\"""#);
        assert_eq!(line("p", &[r#"a"b"#]), r#""p" "a\"b""#);
    }

    #[test]
    fn backslashes_are_only_doubled_where_they_would_escape_a_quote() {
        assert_eq!(line("p", &[r"C:\a\b"]), r#""p" C:\a\b"#);
        assert_eq!(line("p", &[r"C:\a b\c"]), r#""p" "C:\a b\c""#);
        assert_eq!(line("p", &[r"C:\a b\"]), r#""p" "C:\a b\\""#);
        assert_eq!(line("p", &[r#"a\\"b"#]), r#""p" "a\\\\\"b""#);
        assert_eq!(line("p", &[r"plain\"]), r#""p" plain\"#);
    }

    #[test]
    fn windows_splits_the_line_back_into_the_same_arguments() {
        let program = r"C:\Program Files\Notch\notch.exe";
        let args = [
            "--plain",
            "",
            "two words",
            "tab\there",
            r"C:\folder with space\",
            r"C:\no-space\",
            r#"say "hello""#,
            r#"\\"#,
            r#"ends with quote""#,
            r#"a\\\"b c"#,
            r#"\"#,
            r#"""#,
            "caf\u{e9} \u{2014} na\u{ef}ve",
        ];
        let line = command_line(OsStr::new(program), &args);
        let mut expected = vec![program.to_owned()];
        expected.extend(args.iter().map(|arg| (*arg).to_owned()));
        assert_eq!(split(&line), expected);
    }

    #[test]
    fn os_strings_are_taken_as_they_are() {
        let args = [OsString::from("a b"), OsString::from("c")];
        let line = command_line(OsStr::new("p"), &args);
        assert_eq!(split(&line), ["p", "a b", "c"]);
    }
}
