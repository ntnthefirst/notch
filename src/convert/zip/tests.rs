//! The ZIP engine against a `tar.exe` that is played.

use super::testing::tar;
use super::*;
use crate::children::fake::FakeChildren;
use crate::platform::scratch::Scratch;

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn engine(inputs: Vec<PathBuf>, children: &FakeChildren) -> Zip {
    Zip::new(inputs, Arc::new(children.clone()))
}

fn zip(inputs: &[PathBuf]) -> Result<Vec<PathBuf>, Stop> {
    engine(inputs.to_vec(), &tar()).run(&Task::alone())
}

/// What the played tar packed.
fn packed(zip: &Path) -> Vec<String> {
    let text = fs::read_to_string(zip).unwrap();
    text.lines().map(str::to_owned).collect()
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

    let made = zip(&[notes, photos]).unwrap();
    assert_eq!(made, [folder.join("my notes.zip")]);
    assert_eq!(names(&folder), ["my notes.txt", "my notes.zip", "photos"]);
    assert_eq!(packed(&made[0]), ["my notes.txt", "photos"]);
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
    assert_eq!(packed(&made[0]), ["./-x.txt", "./@list.txt"]);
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
    assert_eq!(packed(&made[0]), ["a.txt", "c.txt", "b.txt"]);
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
    assert_eq!(packed(&made[0]), ["report.txt"]);
}

#[test]
fn a_missing_tar_is_said_in_one_sentence() {
    let scratch = Scratch::new("zip-no-tar");
    let folder = scratch.path().to_owned();
    let file = folder.join("report.txt");
    fs::write(&file, "text").unwrap();
    let scene = tar();
    for program in [None, Some(folder.join("tar.exe"))] {
        let engine = Zip {
            tar: program,
            ..engine(vec![file.clone()], &scene)
        };
        assert_eq!(
            engine.run(&Task::alone()),
            Err(Stop::Failed(Text::ConvertNoTar))
        );
    }
    assert!(scene.asked().is_empty());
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
    assert_eq!(engine(vec![file], &tar()).run(&task), Err(Stop::Cancelled));
    assert_eq!(names(&folder), ["report.txt"]);
}

#[test]
fn a_tar_that_does_not_finish_leaves_nothing_behind() {
    let scratch = Scratch::new("zip-unfinished");
    let folder = scratch.path().to_owned();
    let file = folder.join("report.txt");
    fs::write(&file, "text").unwrap();
    let scene = tar();
    for (failure, stop) in [
        (Failure::TimedOut, Text::ConvertTooSlow.into()),
        (Failure::Cancelled, Stop::Cancelled),
    ] {
        scene.answer(Err(failure));
        let outcome = engine(vec![file.clone()], &scene).run(&Task::alone());
        assert_eq!(outcome, Err(stop));
        assert_eq!(names(&folder), ["report.txt"]);
    }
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
