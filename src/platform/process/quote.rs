//! Command lines the way Windows programs take them apart.
//!
//! Windows hands a program one string, and the program's own runtime
//! splits it into arguments. Quoting has to undo that split exactly, or an
//! argument with a space or a quote in it arrives as something else.

/// The command line for `program` with `args`, which the child splits back
/// into exactly these strings.
///
/// `None` when it cannot be written down: a string with a zero character
/// would cut the line short, and a program name cannot hold a quote.
pub fn command_line<S: AsRef<str>>(program: &str, args: &[S]) -> Option<String> {
    let cut_short = |text: &str| text.contains('\0');
    if program.is_empty() || program.contains('"') || cut_short(program) {
        return None;
    }
    if args.iter().any(|arg| cut_short(arg.as_ref())) {
        return None;
    }
    // The program name is read by simpler rules than the arguments: a
    // quote opens, the next quote closes, and a backslash means nothing.
    let mut line = format!("\"{program}\"");
    for arg in args {
        line.push(' ');
        push_argument(&mut line, arg.as_ref());
    }
    Some(line)
}

/// One argument, quoted when it has to be.
pub fn argument(arg: &str) -> String {
    let mut quoted = String::with_capacity(arg.len() + 2);
    push_argument(&mut quoted, arg);
    quoted
}

fn push_argument(line: &mut String, arg: &str) {
    let plain = !arg.is_empty() && !arg.contains([' ', '\t', '\n', '\x0b', '"']);
    if plain {
        line.push_str(arg);
        return;
    }
    line.push('"');
    let mut backslashes = 0;
    for character in arg.chars() {
        match character {
            '\\' => backslashes += 1,
            '"' => {
                // Backslashes in front of a quote are read in pairs, so
                // each is doubled, and one more escapes the quote itself.
                push_backslashes(line, backslashes * 2 + 1);
                line.push('"');
                backslashes = 0;
            }
            other => {
                push_backslashes(line, backslashes);
                line.push(other);
                backslashes = 0;
            }
        }
    }
    // These end up in front of the closing quote, so they are doubled too.
    push_backslashes(line, backslashes * 2);
    line.push('"');
}

fn push_backslashes(line: &mut String, count: usize) {
    line.extend(std::iter::repeat_n('\\', count));
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
