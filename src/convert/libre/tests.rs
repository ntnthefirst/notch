//! The engine against a LibreOffice that is played here. The real one
//! is never started: what it would be told is checked as text.
//!
//! The played one writes what the real one would: a file named after
//! the source, in the folder for results. A source called `broken`
//! fails, and one called `silent` reports success without a result.

use super::*;
use crate::children::fake::{FakeChildren, ended};
use crate::children::{Failure, Output};
use crate::convert::sealed::testing::sealed_document;
use crate::platform::scratch::Scratch;

/// Where a command tells LibreOffice to put its result.
fn results(command: &Command) -> PathBuf {
    let told = command.args();
    assert_eq!(told[told.len() - 3], "--outdir");
    PathBuf::from(&told[told.len() - 2])
}

/// The file a command gives LibreOffice to open.
fn source(command: &Command) -> PathBuf {
    PathBuf::from(command.args().last().unwrap())
}

fn play(command: &Command) -> Result<Output, Failure> {
    let word = "docx:MS Word 2007 XML";
    let to_word = command.args().iter().any(|argument| argument == word);
    let extension = if to_word { "docx" } else { "pdf" };
    let source = source(command);
    let stem = source.file_stem().unwrap().to_string_lossy().into_owned();
    match stem.as_str() {
        "broken" => return Ok(ended(1)),
        "silent" => {}
        _ => {
            let result = results(command).join(format!("{stem}.{extension}"));
            fs::write(result, format!("{stem} as {extension}")).unwrap();
        }
    }
    Ok(ended(0))
}

struct Bench {
    scratch: Scratch,
    played: FakeChildren,
}

impl Bench {
    fn new(tag: &str) -> Self {
        let scratch = Scratch::new(tag);
        for folder in ["files", "room"] {
            fs::create_dir(scratch.path().join(folder)).unwrap();
        }
        // Stands in for the program: the engine only checks it is there.
        fs::write(scratch.path().join(PROGRAM), "not a program").unwrap();
        let played = FakeChildren::new();
        played.plays(play);
        Self { scratch, played }
    }

    fn file(&self, name: &str) -> PathBuf {
        let path = self.scratch.path().join("files").join(name);
        fs::write(&path, format!("the original {name}")).unwrap();
        path
    }

    fn engine(&self, inputs: Vec<PathBuf>, wanted: Wanted) -> Libre {
        Libre {
            inputs,
            wanted,
            program: Some(self.scratch.path().join(PROGRAM)),
            children: Arc::new(self.played.clone()),
            room: self.scratch.path().join("room"),
        }
    }

    fn to_pdf(&self, names: &[&str]) -> Result<Vec<PathBuf>, Stop> {
        let inputs = names.iter().map(|name| self.file(name)).collect();
        self.engine(inputs, Wanted::Pdf).run(&Task::alone())
    }

    fn files(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.scratch.path().join("files"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    fn room_is_empty(&self) -> bool {
        fs::read_dir(self.scratch.path().join("room"))
            .unwrap()
            .count()
            == 0
    }
}

#[test]
fn documents_become_pdfs_beside_the_originals() {
    let bench = Bench::new("libre-all");
    let taken = bench.file("b.pdf");
    let task = Task::alone();
    let inputs = vec![
        bench.file("a.docx"),
        bench.file("b.ods"),
        bench.file("notes.txt"),
    ];
    let made = bench.engine(inputs, Wanted::Pdf).run(&task).unwrap();
    let names: Vec<_> = made.iter().map(|path| path.file_name().unwrap()).collect();
    assert_eq!(names, ["a.pdf", "b (2).pdf"]);
    assert_eq!(fs::read_to_string(&made[1]).unwrap(), "b as pdf");
    assert_eq!(fs::read_to_string(taken).unwrap(), "the original b.pdf");
    assert_eq!(
        bench.files(),
        [
            "a.docx",
            "a.pdf",
            "b (2).pdf",
            "b.ods",
            "b.pdf",
            "notes.txt"
        ]
    );
    assert!(bench.room_is_empty());
    assert_eq!(task.reached(), 1.0);

    // Each file got a folder of its own for its result, and all of
    // them the same profile, inside the room that is gone again.
    let told = bench.played.asked();
    assert_eq!(told.len(), 2);
    let room = bench.scratch.path().join("room");
    assert_ne!(results(&told[0]), results(&told[1]));
    assert!(results(&told[0]).starts_with(&room));
    assert_eq!(told[0].args()[7], told[1].args()[7]);
    // It was given copies, never the files themselves.
    for (command, name) in told.iter().zip(["a.docx", "b.ods"]) {
        let opened = source(command);
        assert!(opened.starts_with(&room) && opened.ends_with(name));
    }
    assert_eq!(told[0].program(), bench.scratch.path().join(PROGRAM));
}

#[test]
fn a_pdf_becomes_a_word_document() {
    let bench = Bench::new("libre-word");
    let pdf = bench.file("letter.pdf");
    fs::write(&pdf, "%PDF-1.7 and so on").unwrap();
    let made = bench
        .engine(vec![pdf], Wanted::Word)
        .run(&Task::alone())
        .unwrap();
    assert_eq!(made[0].file_name().unwrap(), "letter.docx");
    assert_eq!(fs::read_to_string(&made[0]).unwrap(), "letter as docx");
}

#[test]
fn a_failure_leaves_nothing_behind() {
    for name in ["broken.docx", "silent.docx"] {
        let bench = Bench::new("libre-fault");
        let outcome = bench.to_pdf(&["a.docx", name]);
        assert_eq!(outcome, Err(Stop::Failed(Text::ConvertFailed)));
        assert_eq!(bench.files(), ["a.docx", name]);
        assert!(bench.room_is_empty());
    }
}

#[test]
fn a_libreoffice_that_does_not_finish_leaves_nothing_behind() {
    let bench = Bench::new("libre-slow");
    for (failure, stop) in [
        (Failure::TimedOut, Text::ConvertTooSlow.into()),
        (Failure::Cancelled, Stop::Cancelled),
    ] {
        bench.played.answer(Err(failure));
        assert_eq!(bench.to_pdf(&["a.docx"]), Err(stop));
        assert_eq!(bench.files(), ["a.docx"]);
        assert!(bench.room_is_empty());
    }
}

#[test]
fn what_cannot_be_converted_is_said_before_anything_runs() {
    let bench = Bench::new("libre-refuse");
    assert_eq!(
        bench.to_pdf(&["notes.txt"]),
        Err(Stop::Failed(Text::ConvertNothing))
    );
    let secret = bench.file("secret.xlsx");
    fs::write(&secret, sealed_document()).unwrap();
    let outcome = bench.engine(vec![secret], Wanted::Pdf).run(&Task::alone());
    assert_eq!(outcome, Err(Stop::Failed(Text::ConvertProtected)));

    let mut gone = bench.engine(vec![bench.file("a.docx")], Wanted::Pdf);
    gone.program = Some(bench.scratch.path().join("removed").join(PROGRAM));
    assert_eq!(
        gone.run(&Task::alone()),
        Err(Stop::Failed(Text::ConvertNoOffice))
    );
    gone.program = None;
    assert_eq!(
        gone.run(&Task::alone()),
        Err(Stop::Failed(Text::ConvertNoOffice))
    );

    let cancelled = Task::alone();
    cancelled.cancel();
    let outcome = bench
        .engine(vec![bench.file("a.docx")], Wanted::Pdf)
        .run(&cancelled);
    assert_eq!(outcome, Err(Stop::Cancelled));
    assert!(bench.played.asked().is_empty());
    assert!(bench.room_is_empty());
}

#[test]
fn libreoffice_is_told_to_stay_hidden_and_keep_to_itself() {
    let told = command(
        Path::new(r"C:\Program Files\LibreOffice\program\soffice.exe"),
        Path::new(r"C:\Users\Jan\Mijn brief.docx"),
        Path::new(r"C:\Temp\notch-1-0\0"),
        Path::new(r"C:\Temp\notch-1-0\profile"),
        Wanted::Pdf,
    )
    .unwrap();
    assert_eq!(
        told.program(),
        Path::new(r"C:\Program Files\LibreOffice\program\soffice.exe")
    );
    assert_eq!(
        told.args(),
        [
            "--headless",
            "--invisible",
            "--norestore",
            "--nologo",
            "--nodefault",
            "--nofirststartwizard",
            "--nolockcheck",
            "-env:UserInstallation=file:///C:/Temp/notch-1-0/profile",
            "--convert-to",
            "pdf",
            "--outdir",
            r"C:\Temp\notch-1-0\0",
            r"C:\Users\Jan\Mijn brief.docx",
        ]
    );
}

#[test]
fn a_pdf_is_opened_as_text_for_word() {
    let word = command(
        Path::new("soffice.exe"),
        Path::new(r"C:\a.pdf"),
        Path::new(r"C:\out"),
        Path::new(r"C:\profile"),
        Wanted::Word,
    )
    .unwrap();
    assert_eq!(
        word.args()[8..],
        [
            "--infilter=writer_pdf_import",
            "--convert-to",
            "docx:MS Word 2007 XML",
            "--outdir",
            r"C:\out",
            r"C:\a.pdf",
        ]
    );
    // Without an address for the profile there is nothing to run.
    let nowhere = Path::new(r"\\server\share\profile");
    let source = Path::new(r"C:\a.docx");
    let nothing = command(
        Path::new("soffice.exe"),
        source,
        source,
        nowhere,
        Wanted::Pdf,
    );
    assert!(nothing.is_none());
}

#[test]
fn a_folder_becomes_an_address() {
    let url = |path: &str| file_url(Path::new(path));
    assert_eq!(
        url(r"C:\Temp\notch-12-3\profile").unwrap(),
        "file:///C:/Temp/notch-12-3/profile"
    );
    assert_eq!(
        url(r"D:\Users\Zoë de Wit\AppData\Local\Temp\a#b%c").unwrap(),
        "file:///D:/Users/Zo%C3%AB%20de%20Wit/AppData/Local/Temp/a%23b%25c"
    );
    assert_eq!(url(r"\\server\share\x"), None);
    assert_eq!(url(r"relative\folder"), None);
    assert_eq!(url("C:"), None);
    assert_eq!(url(""), None);
}

#[test]
fn the_registry_is_believed_before_the_standard_place() {
    let found = candidates(
        vec![r"E:\Apps\LibreOffice\program".to_owned()],
        vec![
            PathBuf::from(r"C:\Program Files"),
            PathBuf::from(r"C:\Program Files (x86)"),
        ],
    );
    assert_eq!(
        found,
        [
            PathBuf::from(r"E:\Apps\LibreOffice\program\soffice.exe"),
            PathBuf::from(r"C:\Program Files\LibreOffice\program\soffice.exe"),
            PathBuf::from(r"C:\Program Files (x86)\LibreOffice\program\soffice.exe"),
        ]
    );
    assert!(candidates(Vec::new(), Vec::new()).is_empty());
    // Asking where it is starts nothing, whatever this PC answers.
    if let Some(program) = installed() {
        assert!(program.is_file());
    }
}

#[test]
fn only_a_single_result_counts() {
    let scratch = Scratch::new("libre-only");
    assert_eq!(only_file(scratch.path(), "pdf"), None);
    fs::write(scratch.path().join("a.PDF"), "x").unwrap();
    fs::write(scratch.path().join("a.log"), "x").unwrap();
    fs::create_dir(scratch.path().join("folder.pdf")).unwrap();
    assert_eq!(
        only_file(scratch.path(), "pdf"),
        Some(scratch.path().join("a.PDF"))
    );
    fs::write(scratch.path().join("b.pdf"), "x").unwrap();
    assert_eq!(only_file(scratch.path(), "pdf"), None);
    assert_eq!(only_file(&scratch.path().join("missing"), "pdf"), None);
}
