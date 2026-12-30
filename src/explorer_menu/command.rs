//! The text that an entry holds about the program: the command Explorer
//! runs and where the icon is. Pure text handling.
//!
//! Explorer keeps a command as one line. It puts the path of the file in
//! the place of `%1`, as it is, and starts the line. The program then
//! takes the line apart again, by the rules of every Windows program. So
//! the line has to be written in a way that both steps leave whole.

use crate::brand::ids::{APP_ICON, TRAY_DARK_ICON, TRAY_LIGHT_ICON};
use crate::platform::process::quote;

// The first icon in a program file is the one with the lowest number.
// The entries show the app icon only for as long as that is this one.
const _: () = assert!(APP_ICON < TRAY_LIGHT_ICON && APP_ICON < TRAY_DARK_ICON);

/// Where Explorer puts the path of the file. Between quotes, so a space in
/// the path cannot split it in two. The path of a file holds no quote and
/// does not end in a backslash, which are the two things that could still
/// break out of the quotes.
const FILE: &str = "\"%1\"";

/// The command that starts `program` with `option` and the file.
///
/// `None` when it cannot be written down. A program name cannot hold a
/// quote. And a percent sign in it would be read by Explorer as the start
/// of a placeholder, with no documented way to say that it is not one.
pub fn for_entry(program: &str, option: &str) -> Option<String> {
    if program.contains('%') || option.contains('%') {
        return None;
    }
    let line = quote::command_line(program, &[option])?;
    Some(format!("{line} {FILE}"))
}

/// Where Explorer finds the icon of an entry: the first icon in the
/// program file, which is the app icon.
///
/// Explorer reads the number after the first comma, so a program in a
/// folder with a comma in its name gets no icon; its entries still work.
pub fn icon(program: &str) -> String {
    format!("{program},0")
}

/// Whether two paths lead to the same place. Windows paths do not tell
/// upper from lower case, and either slash separates folders.
pub fn same_place(a: &str, b: &str) -> bool {
    let fold = |c: char| if c == '/' { '\\' } else { c };
    let folded = |path: &str| -> Vec<char> {
        path.chars()
            .map(fold)
            .flat_map(char::to_lowercase)
            .collect()
    };
    folded(a) == folded(b)
}

#[cfg(test)]
mod tests {
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::UI::Shell::CommandLineToArgvW;
    use windows::core::HSTRING;

    use super::*;

    /// Splits a command line the way Windows does.
    fn split(line: &str) -> Vec<String> {
        let line = HSTRING::from(line);
        let mut count = 0;
        // SAFETY: the line is null-terminated and outlives the call, and
        // `count` is valid for the write.
        let parts = unsafe { CommandLineToArgvW(&line, &mut count) };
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

    /// What the program is started with once Explorer has put `file` into
    /// the command.
    fn started_with(program: &str, option: &str, file: &str) -> Vec<String> {
        let command = for_entry(program, option).unwrap();
        split(&command.replace("%1", file))
    }

    #[test]
    fn the_command_is_the_quoted_program_the_option_and_the_quoted_file() {
        assert_eq!(
            for_entry(r"C:\Program Files\Notch\notch.exe", "--keep").as_deref(),
            Some(r#""C:\Program Files\Notch\notch.exe" --keep "%1""#)
        );
        assert_eq!(
            for_entry(r"C:\Apps\notch.exe", "--send").as_deref(),
            Some(r#""C:\Apps\notch.exe" --send "%1""#)
        );
    }

    #[test]
    fn program_and_file_arrive_whole_whatever_is_in_their_paths() {
        let programs = [
            r"C:\Apps\notch.exe",
            r"C:\Program Files\Notch (2)\notch.exe",
            "C:\\Gebruikers\\Zo\u{eb} M\u{fc}ller\\\u{65e5}\u{672c}\\notch.exe",
            r"\\server\gedeelde map\notch.exe",
            // A folder, not a program: still one whole argument.
            r"C:\Eigen map\",
            r"C:\a\\b\notch.exe",
        ];
        let files = [
            r"C:\a.txt",
            r"C:\Mijn documenten\plan 2 (def).pdf",
            "D:\\foto's\\caf\u{e9} \u{2014} \u{65e5}\u{672c}.png",
            r"C:\map\50% korting & meer ^1 !.txt",
            r"\\nas\share\a  b\c.d.e",
            r"C:\map\--convert",
            r"C:\map\eindigt op spatie \x.txt",
        ];
        for program in programs {
            for file in files {
                assert_eq!(
                    started_with(program, "--convert", file),
                    [program, "--convert", file],
                    "{program} with {file}"
                );
            }
        }
    }

    #[test]
    fn a_program_that_cannot_be_written_down_gets_no_command() {
        assert_eq!(for_entry("", "--keep"), None);
        assert_eq!(for_entry("C:\\a\"b\\notch.exe", "--keep"), None);
        assert_eq!(for_entry("C:\\a\0b\\notch.exe", "--keep"), None);
        assert_eq!(for_entry(r"C:\100%\notch.exe", "--keep"), None);
        assert_eq!(for_entry(r"C:\%1\notch.exe", "--keep"), None);
        assert_eq!(for_entry(r"C:\Apps\notch.exe", "--%1"), None);
    }

    #[test]
    fn a_path_that_ends_in_a_backslash_would_not_come_through() {
        // Why the entries are for files only: the root of a drive is the
        // one path that ends this way, and it is no file.
        let parts = started_with(r"C:\Apps\notch.exe", "--keep", r"C:\");
        assert_ne!(parts, [r"C:\Apps\notch.exe", "--keep", r"C:\"]);
    }

    #[test]
    fn the_icon_is_the_first_one_in_the_program_file() {
        assert_eq!(
            icon(r"C:\Program Files\Notch\notch.exe"),
            r"C:\Program Files\Notch\notch.exe,0"
        );
    }

    #[test]
    fn the_same_place_is_told_whatever_the_case_or_the_slashes() {
        assert!(same_place(
            r"C:\Program Files\Notch\notch.exe",
            "c:/program files/NOTCH/Notch.exe"
        ));
        assert!(!same_place(
            r"C:\Program Files\Notch\notch.exe",
            r"D:\Program Files\Notch\notch.exe"
        ));
        assert!(!same_place(r"C:\a\notch.exe", r"C:\a\notch.exe "));
    }
}
