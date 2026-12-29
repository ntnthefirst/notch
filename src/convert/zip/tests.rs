//! The ZIP engine against the real `tar.exe`, run hidden.

use std::sync::atomic::AtomicBool;

use super::*;
use crate::platform::scratch::Scratch;

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn zip(inputs: &[PathBuf]) -> Result<Vec<PathBuf>, Stop> {
    Zip::new(inputs.to_vec()).run(&Task::alone())
}

/// The names in a ZIP, read from its central directory, each with
/// whether it is marked as UTF-8.
fn entries(zip: &Path) -> Vec<(String, bool)> {
    let bytes = fs::read(zip).unwrap();
    let u16_at = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]) as usize;
    let u32_at = |at: usize| u16_at(at) | u16_at(at + 2) << 16;
    let end = bytes.windows(4).rposition(|w| w == b"PK\x05\x06").unwrap();
    let (count, mut at) = (u16_at(end + 10), u32_at(end + 16));
    let mut entries = Vec::new();
    for _ in 0..count {
        assert_eq!(&bytes[at..at + 4], b"PK\x01\x02");
        let utf8 = u16_at(at + 8) & 0x800 != 0;
        let (name, extra, comment) = (u16_at(at + 28), u16_at(at + 30), u16_at(at + 32));
        let text = String::from_utf8(bytes[at + 46..at + 46 + name].to_vec()).unwrap();
        entries.push((text, utf8));
        at += 46 + name + extra + comment;
    }
    entries.sort();
    entries
}

/// Unpacks a ZIP with the same hidden tar, to read back what went in.
fn unpack(zip: &Path, into: &Path) {
    fs::create_dir_all(into).unwrap();
    let tar = folders::system().unwrap().join("tar.exe");
    let command = Command::new(tar, ZIP_TIMEOUT)
        .arg("-xf")
        .arg(zip.to_str().unwrap())
        .arg("-C")
        .arg(into.to_str().unwrap());
    let output = process::run(&command, &AtomicBool::new(false), &mut || {}).unwrap();
    assert_eq!(
        output.code,
        0,
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn files_and_folders_go_into_one_zip_beside_the_first() {
    let scratch = Scratch::new("zip-basic");
    let folder = scratch.path().to_owned();
    let notes = folder.join("my notes.txt");
    let photos = folder.join("photos");
    fs::write(&notes, "remember the milk").unwrap();
    fs::create_dir_all(photos.join("2024")).unwrap();
    fs::write(photos.join("2024").join("caf\u{e9}.txt"), "espresso").unwrap();
    fs::write(photos.join("empty.txt"), "").unwrap();

    let task = Task::alone();
    let made = Zip::new(vec![notes, photos]).run(&task).unwrap();
    assert_eq!(made, [folder.join("my notes.zip")]);
    assert_eq!(names(&folder), ["my notes.txt", "my notes.zip", "photos"]);

    let listed = entries(&made[0]);
    let listed: Vec<&str> = listed.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        listed,
        [
            "my notes.txt",
            "photos/",
            "photos/2024/",
            "photos/2024/caf\u{e9}.txt",
            "photos/empty.txt",
        ]
    );
    let out = folder.join("unpacked");
    unpack(&made[0], &out);
    let read = |path: &str| fs::read_to_string(out.join(path)).unwrap();
    assert_eq!(read("my notes.txt"), "remember the milk");
    assert_eq!(read("photos/2024/caf\u{e9}.txt"), "espresso");
    assert_eq!(read("photos/empty.txt"), "");
}

#[test]
fn names_beyond_ascii_are_stored_as_utf8() {
    let scratch = Scratch::new("zip-utf8");
    let folder = scratch.path().to_owned();
    let file = folder.join("\u{e9}\u{e9}n caf\u{e9}.txt");
    if !fits_legacy(file.file_name().unwrap()) {
        // On a PC whose code page has no "e" with an accent, the refusal
        // is tested instead, below.
        return;
    }
    fs::write(&file, "x").unwrap();
    let made = zip(&[file]).unwrap();
    assert_eq!(made, [folder.join("\u{e9}\u{e9}n caf\u{e9}.zip")]);
    assert_eq!(
        entries(&made[0]),
        [("\u{e9}\u{e9}n caf\u{e9}.txt".to_owned(), true)]
    );
}

#[test]
fn names_that_look_like_options_are_taken_as_files() {
    let scratch = Scratch::new("zip-odd-names");
    let folder = scratch.path().to_owned();
    let (dash, at) = (folder.join("-x.txt"), folder.join("@list.txt"));
    fs::write(&dash, "dash").unwrap();
    fs::write(&at, "at").unwrap();
    let made = zip(&[dash, at]).unwrap();
    assert_eq!(made, [folder.join("-x.zip")]);

    let out = folder.join("unpacked");
    unpack(&made[0], &out);
    assert_eq!(fs::read_to_string(out.join("-x.txt")).unwrap(), "dash");
    assert_eq!(fs::read_to_string(out.join("@list.txt")).unwrap(), "at");
}

#[test]
fn files_from_different_folders_each_keep_only_their_own_name() {
    let scratch = Scratch::new("zip-two-folders");
    let folder = scratch.path().to_owned();
    let (here, there) = (folder.join("here"), folder.join("over there"));
    fs::create_dir_all(&here).unwrap();
    fs::create_dir_all(&there).unwrap();
    fs::write(here.join("a.txt"), "a").unwrap();
    fs::write(there.join("b.txt"), "b").unwrap();
    fs::write(here.join("c.txt"), "c").unwrap();

    let inputs = [here.join("a.txt"), there.join("b.txt"), here.join("c.txt")];
    let made = zip(&inputs).unwrap();
    assert_eq!(made, [here.join("a.zip")]);
    let listed: Vec<String> = entries(&made[0]).into_iter().map(|entry| entry.0).collect();
    assert_eq!(listed, ["a.txt", "b.txt", "c.txt"]);
    assert_eq!(names(&there), ["b.txt"]);
}

#[test]
fn an_existing_zip_is_never_overwritten() {
    let scratch = Scratch::new("zip-taken");
    let folder = scratch.path().to_owned();
    let file = folder.join("report.txt");
    fs::write(&file, "text").unwrap();
    fs::write(folder.join("report.zip"), "not really a zip").unwrap();

    let made = zip(&[file]).unwrap();
    assert_eq!(made, [folder.join("report (2).zip")]);
    let old = fs::read_to_string(folder.join("report.zip")).unwrap();
    assert_eq!(old, "not really a zip");
    assert_eq!(entries(&made[0]), [("report.txt".to_owned(), false)]);
}

#[test]
fn a_missing_tar_is_said_in_one_sentence() {
    let scratch = Scratch::new("zip-no-tar");
    let folder = scratch.path().to_owned();
    let file = folder.join("report.txt");
    fs::write(&file, "text").unwrap();
    for tar in [None, Some(folder.join("tar.exe"))] {
        let engine = Zip {
            inputs: vec![file.clone()],
            tar,
        };
        assert_eq!(
            engine.run(&Task::alone()),
            Err(Stop::Failed(Text::ConvertNoTar))
        );
    }
    assert_eq!(names(&folder), ["report.txt"]);
}

#[test]
fn a_name_tar_cannot_take_is_refused_before_anything_is_written() {
    let scratch = Scratch::new("zip-names");
    let folder = scratch.path().to_owned();
    let sub = folder.join("mixed");
    fs::create_dir(&sub).unwrap();
    let odd = sub.join("\u{65e5}\u{672c} \u{3b5}\u{3bb} \u{5e2}\u{5d1}.txt");
    fs::write(&odd, "x").unwrap();
    if fits_legacy(odd.file_name().unwrap()) {
        // Windows runs in UTF-8 here, so every name can be zipped.
        assert!(zip(&[sub]).is_ok());
        return;
    }
    // Refused when it is chosen itself, and when it sits inside a folder.
    assert_eq!(zip(&[odd]), Err(Stop::Failed(Text::ConvertZipNames)));
    assert_eq!(zip(&[sub]), Err(Stop::Failed(Text::ConvertZipNames)));
    assert_eq!(names(&folder), ["mixed"]);
}

#[test]
fn a_failing_tar_leaves_nothing_behind() {
    let scratch = Scratch::new("zip-failed");
    let folder = scratch.path().to_owned();
    let gone = folder.join("gone.txt");
    assert_eq!(zip(&[gone]), Err(Stop::Failed(Text::ConvertZipFailed)));
    assert_eq!(names(&folder), Vec::<String>::new());
}

#[test]
fn a_cancelled_zip_leaves_nothing_behind() {
    let scratch = Scratch::new("zip-cancelled");
    let folder = scratch.path().to_owned();
    let file = folder.join("report.txt");
    fs::write(&file, "text").unwrap();
    let task = Task::alone();
    task.cancel();
    let engine = Zip::new(vec![file]);
    assert_eq!(engine.run(&task), Err(Stop::Cancelled));
    assert_eq!(names(&folder), ["report.txt"]);
}

#[test]
fn nothing_to_zip_is_said_too() {
    assert_eq!(zip(&[]), Err(Stop::Failed(Text::ConvertNothing)));
    assert_eq!(
        zip(&[PathBuf::from(r"C:\")]),
        Err(Stop::Failed(Text::ConvertNothing))
    );
}

#[test]
fn tar_is_started_in_the_folder_of_the_first_file() {
    let home = Path::new(r"C:\home");
    let inputs = [
        PathBuf::from(r"C:\home\a.txt"),
        PathBuf::from(r"C:\else where\b.txt"),
        PathBuf::from(r"C:\home\-c.txt"),
    ];
    let told = arguments(OsStr::new("a.zip.part"), home, &inputs).unwrap();
    assert_eq!(
        told,
        [
            "--format",
            "zip",
            "--options",
            "hdrcharset=UTF-8",
            "-cf",
            "a.zip.part",
            "a.txt",
            "./-c.txt",
            "-C",
            r"C:\else where",
            "b.txt",
        ]
    );
}
