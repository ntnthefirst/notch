//! The command line that the list holds for a program. Pure text handling.

use std::path::Path;

/// The command that starts `program`. Quoted, so a space in the path
/// cannot split it in two.
pub fn for_program(program: &Path) -> String {
    format!("\"{}\"", program.display())
}

/// How the name of a program ends.
const PROGRAM_ENDING: &str = ".exe";

/// The program a command starts: its first part, without the quotes.
///
/// A command without quotes ends its program at the first `.exe` that a
/// space or the end follows, as a path may hold spaces of its own. Without
/// such an ending the program is the first word.
pub fn program_of(command: &str) -> &str {
    let command = command.trim();
    if let Some(quoted) = command.strip_prefix('"') {
        return quoted.split('"').next().unwrap_or(quoted);
    }
    let ending = command.match_indices('.').find_map(|(at, _)| {
        let end = at + PROGRAM_ENDING.len();
        let candidate = command.get(at..end)?;
        let ends_there = command[end..]
            .chars()
            .next()
            .is_none_or(char::is_whitespace);
        (candidate.eq_ignore_ascii_case(PROGRAM_ENDING) && ends_there).then_some(end)
    });
    match ending {
        Some(end) => &command[..end],
        None => command.split_whitespace().next().unwrap_or(command),
    }
}

/// Whether two commands start the program at the same path. Windows paths
/// do not tell upper from lower case, and either slash separates folders.
pub fn same_program(a: &str, b: &str) -> bool {
    let (a, b) = (program_of(a), program_of(b));
    !a.is_empty() && same_path(a, b)
}

/// Whether two commands start a program with the same file name, wherever
/// it is.
pub fn same_file_name(a: &str, b: &str) -> bool {
    let (a, b) = (file_name(program_of(a)), file_name(program_of(b)));
    !a.is_empty() && same_path(a, b)
}

fn same_path(a: &str, b: &str) -> bool {
    let fold = |c: char| if c == '/' { '\\' } else { c };
    a.chars()
        .map(fold)
        .flat_map(char::to_lowercase)
        .eq(b.chars().map(fold).flat_map(char::to_lowercase))
}

fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_is_the_quoted_path() {
        let program = Path::new(r"C:\Program Files\Notch\notch.exe");
        assert_eq!(
            for_program(program),
            r#""C:\Program Files\Notch\notch.exe""#
        );
    }

    #[test]
    fn the_program_of_a_quoted_command_ends_at_the_closing_quote() {
        assert_eq!(
            program_of(r#""C:\Program Files\Notch\notch.exe" --quiet"#),
            r"C:\Program Files\Notch\notch.exe"
        );
        assert_eq!(program_of(r#"  "C:\a b\x.exe""#), r"C:\a b\x.exe");
        // A quote that is never closed takes the rest.
        assert_eq!(program_of(r#""C:\a b\x.exe"#), r"C:\a b\x.exe");
    }

    #[test]
    fn the_program_of_a_plain_command_ends_where_its_name_ends() {
        assert_eq!(
            program_of(r"C:\Apps\notch.exe --quiet"),
            r"C:\Apps\notch.exe"
        );
        assert_eq!(program_of(r"C:\Apps\notch.exe"), r"C:\Apps\notch.exe");
        // Spaces in the path, and a folder that only looks like a program.
        assert_eq!(
            program_of(r"C:\Program Files\Notch\NOTCH.EXE --quiet"),
            r"C:\Program Files\Notch\NOTCH.EXE"
        );
        assert_eq!(
            program_of(r"C:\my.exercises\notch.exe /x"),
            r"C:\my.exercises\notch.exe"
        );
    }

    #[test]
    fn a_plain_command_without_a_program_name_gives_its_first_word() {
        assert_eq!(program_of("rundll32 shell32.dll,Control"), "rundll32");
        assert_eq!(program_of("ééé.ex"), "ééé.ex");
        assert_eq!(program_of(""), "");
        assert_eq!(program_of("   "), "");
    }

    #[test]
    fn the_same_path_in_another_spelling_is_the_same_program() {
        let ours = for_program(Path::new(r"C:\Apps\Notch\notch.exe"));
        assert!(same_program(&ours, r#""c:\apps\notch\NOTCH.EXE""#));
        assert!(same_program(&ours, "C:/Apps/Notch/notch.exe"));
        assert!(same_program(&ours, r#""C:\Apps\Notch\notch.exe" --quiet"#));
        assert!(!same_program(&ours, r#""D:\Apps\Notch\notch.exe""#));
        assert!(!same_program(&ours, r#""C:\Apps\Notch\notch.exe.bak""#));
    }

    #[test]
    fn letters_beyond_ascii_compare_without_case_too() {
        assert!(same_program(
            r#""C:\Gebruikers\ZOË\notch.exe""#,
            r#""C:\Gebruikers\zoë\notch.exe""#
        ));
    }

    #[test]
    fn the_file_name_is_what_follows_the_last_separator() {
        let ours = for_program(Path::new(r"C:\Apps\Notch\notch.exe"));
        assert!(same_file_name(&ours, r#""D:\Old place\Notch.exe""#));
        assert!(same_file_name(&ours, "notch.exe"));
        assert!(!same_file_name(&ours, r#""D:\Old place\notch-helper.exe""#));
        assert!(!same_file_name(&ours, r#""D:\notch.exe\other.exe""#));
    }

    #[test]
    fn an_empty_command_is_nobodys_program() {
        assert!(!same_program("", ""));
        assert!(!same_file_name("", ""));
        assert!(!same_file_name(r#""""#, r#""""#));
    }
}
