//! The engine against an Office that is played by a script. The real
//! one is never started here. The script is in [`super::played`].

use std::fs;

use super::played::{Bench, Gate, LONG, PROCESS, Played, SHORT};
use super::*;
use crate::convert::sealed::testing::sealed_document;

#[test]
fn documents_become_pdfs_beside_the_originals_program_by_program() {
    let bench = Bench::new("office-all", Played::new(Some(PROCESS)));
    let inputs: Vec<PathBuf> = ["a.docx", "b.xlsx", "c.doc", "d.pptx"]
        .iter()
        .map(|name| bench.file(name))
        .collect();
    let task = Task::alone();
    let made = bench.engine(inputs, Wanted::Pdf).run(&task).unwrap();

    let names: Vec<_> = made.iter().map(|path| path.file_name().unwrap()).collect();
    assert_eq!(names, ["a.pdf", "b.pdf", "c.pdf", "d.pdf"]);
    assert_eq!(fs::read_to_string(&made[2]).unwrap(), "c.doc as Pdf");
    assert_eq!(
        bench.played.log(),
        [
            "start Word",
            "convert a.docx",
            "convert c.doc",
            "quit Word",
            "start Excel",
            "convert b.xlsx",
            "quit Excel",
            "start PowerPoint",
            "convert d.pptx",
            "quit PowerPoint",
        ]
    );
    assert_eq!(
        bench.files(),
        [
            "a.docx", "a.pdf", "b.pdf", "b.xlsx", "c.doc", "c.pdf", "d.pdf", "d.pptx"
        ]
    );
    let original = bench.scratch.path().join("files").join("b.xlsx");
    assert_eq!(fs::read_to_string(original).unwrap(), "the original b.xlsx");
    assert!(bench.room_is_empty());
    assert_eq!(task.reached(), 1.0);
}

#[test]
fn a_name_that_is_taken_gets_a_number() {
    let bench = Bench::new("office-taken", Played::new(Some(PROCESS)));
    let taken = bench.file("report.pdf");
    let made = bench.to_pdf(&["report.docx"]).unwrap();
    assert_eq!(made[0].file_name().unwrap(), "report (2).pdf");
    assert_eq!(
        fs::read_to_string(taken).unwrap(),
        "the original report.pdf"
    );
}

#[test]
fn a_pdf_becomes_a_word_document() {
    let bench = Bench::new("office-word", Played::new(Some(PROCESS)));
    let pdf = bench.file("letter.pdf");
    fs::write(&pdf, "%PDF-1.7 and so on").unwrap();
    let made = bench
        .engine(vec![pdf], Wanted::Word)
        .run(&Task::alone())
        .unwrap();
    assert_eq!(made[0].file_name().unwrap(), "letter.docx");
    assert_eq!(fs::read_to_string(&made[0]).unwrap(), "letter.pdf as Word");
    assert_eq!(
        bench.played.log(),
        ["start Word", "convert letter.pdf", "quit Word"]
    );
}

#[test]
fn files_office_cannot_open_are_left_out() {
    let bench = Bench::new("office-other", Played::new(Some(PROCESS)));
    let made = bench.to_pdf(&["notes.txt", "a.docx"]).unwrap();
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].file_name().unwrap(), "a.pdf");

    let quiet = Bench::new("office-none", Played::new(Some(PROCESS)));
    assert_eq!(
        quiet.to_pdf(&["notes.txt"]),
        Err(Stop::Failed(Text::ConvertNothing))
    );
    // A sheet is nothing to make a Word document from.
    let sheet = quiet.file("b.xlsx");
    let outcome = quiet.engine(vec![sheet], Wanted::Word).run(&Task::alone());
    assert_eq!(outcome, Err(Stop::Failed(Text::ConvertNothing)));
    let missing = quiet.scratch.path().join("files").join("gone.docx");
    let outcome = quiet.engine(vec![missing], Wanted::Pdf).run(&Task::alone());
    assert_eq!(outcome, Err(Stop::Failed(Text::ConvertCannotRead)));
    assert!(quiet.played.log().is_empty());
}

#[test]
fn a_document_with_a_password_is_refused_before_office_starts() {
    let bench = Bench::new("office-sealed", Played::new(Some(PROCESS)));
    let open = bench.file("open.docx");
    let secret = bench.file("secret.docx");
    fs::write(&secret, sealed_document()).unwrap();
    let outcome = bench
        .engine(vec![open, secret], Wanted::Pdf)
        .run(&Task::alone());
    assert_eq!(outcome, Err(Stop::Failed(Text::ConvertProtected)));
    assert!(bench.played.log().is_empty());
    assert_eq!(bench.files(), ["open.docx", "secret.docx"]);
}

#[test]
fn what_office_reports_becomes_a_sentence_and_leaves_nothing() {
    let cases = [
        ("busy.docx", Text::ConvertOfficeBusy),
        ("protected.doc", Text::ConvertProtected),
        ("broken.docx", Text::ConvertOfficeFailed),
        ("nothing.docx", Text::ConvertOfficeFailed),
    ];
    for (name, sentence) in cases {
        let bench = Bench::new("office-fault", Played::new(Some(PROCESS)));
        // The file before it went well, and is not kept either.
        assert_eq!(bench.to_pdf(&["a.docx", name]), Err(Stop::Failed(sentence)));
        assert_eq!(bench.files(), ["a.docx", name]);
        assert_eq!(bench.played.log().last().unwrap(), "quit Word");
        assert!(bench.room_is_empty());
    }
}

#[test]
fn an_office_that_will_not_start_is_reported() {
    let mut played = Played::new(Some(PROCESS));
    Arc::get_mut(&mut played).unwrap().refuses_to_start = Some(Fault::Busy);
    let bench = Bench::new("office-start", played);
    assert_eq!(
        bench.to_pdf(&["a.docx"]),
        Err(Stop::Failed(Text::ConvertOfficeBusy))
    );
    assert_eq!(bench.played.log(), ["start Word"]);
    assert_eq!(bench.files(), ["a.docx"]);
}

#[test]
fn an_office_that_hangs_is_ended_when_time_is_up() {
    let bench = Bench::new("office-hang", Played::new(Some(PROCESS))).impatient();
    let started = Instant::now();
    let outcome = bench.to_pdf(&["a.docx", "hang.docx", "b.xlsx"]);
    assert_eq!(outcome, Err(Stop::Failed(Text::ConvertOfficeBusy)));
    assert!(started.elapsed() >= SHORT);
    assert_eq!(
        bench.played.log(),
        [
            "start Word",
            "convert a.docx",
            "convert hang.docx",
            &format!("end Word {PROCESS}"),
            "quit Word",
        ]
    );
    assert_eq!(bench.files(), ["a.docx", "b.xlsx", "hang.docx"]);
    assert!(bench.room_is_empty());
}

#[test]
fn an_office_that_was_open_already_is_never_ended() {
    let bench = Bench::new("office-joined", Played::new(None)).impatient();
    let outcome = bench.to_pdf(&["hang.pptx", "next.pptx"]);
    assert_eq!(outcome, Err(Stop::Failed(Text::ConvertOfficeBusy)));
    assert_eq!(
        bench.played.log(),
        ["start PowerPoint", "convert hang.pptx"]
    );

    // The user answers the question at last. What comes of it is thrown
    // away, nothing more is opened, and the program is let go.
    bench.played.open_gate(Gate::Answered);
    bench.played.wait_for("quit PowerPoint");
    assert_eq!(
        bench.played.log(),
        ["start PowerPoint", "convert hang.pptx", "quit PowerPoint"]
    );
    let end = Instant::now() + LONG;
    while bench.files() != ["hang.pptx", "next.pptx"] || !bench.room_is_empty() {
        assert!(Instant::now() < end, "{:?}", bench.files());
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn cancelling_lets_office_finish_its_step_and_quit() {
    let bench = Bench::new("office-cancel", Played::new(Some(PROCESS)));
    let inputs = vec![bench.file("slow.docx"), bench.file("next.docx")];
    let engine = bench.engine(inputs, Wanted::Pdf);
    let task = Task::alone();
    let outcome = thread::scope(|scope| {
        scope.spawn(|| {
            bench.played.wait_for("convert slow.docx");
            task.cancel();
        });
        engine.run(&task)
    });
    assert_eq!(outcome, Err(Stop::Cancelled));
    // Whether the next file was still begun depends on how soon the
    // cancel was seen. Either way Word was left to quit by itself.
    let log = bench.played.log();
    assert_eq!(log[..2], ["start Word", "convert slow.docx"]);
    assert_eq!(log.last().unwrap(), "quit Word");
    assert!(!log.iter().any(|line| line.starts_with("end")), "{log:?}");
    assert_eq!(bench.files(), ["next.docx", "slow.docx"]);
    assert!(bench.room_is_empty());
}

#[test]
fn cancelling_an_office_that_does_not_come_back_ends_it() {
    let bench = Bench::new("office-cancel-hang", Played::new(Some(PROCESS))).graceless();
    let engine = bench.engine(vec![bench.file("hang.xlsx")], Wanted::Pdf);
    let task = Task::alone();
    let outcome = thread::scope(|scope| {
        scope.spawn(|| {
            bench.played.wait_for("convert hang.xlsx");
            task.cancel();
        });
        engine.run(&task)
    });
    assert_eq!(outcome, Err(Stop::Cancelled));
    bench.played.wait_for("quit Excel");
    assert_eq!(
        bench.played.log(),
        [
            "start Excel",
            "convert hang.xlsx",
            &format!("end Excel {PROCESS}"),
            "quit Excel",
        ]
    );
    assert_eq!(bench.files(), ["hang.xlsx"]);
}

#[test]
fn a_start_that_was_reported_just_before_the_stop_is_not_missed() {
    // The driver had said all of this before the watch looked up and
    // stopped it. The program that hangs is still known as ours.
    let (said, events) = mpsc::channel();
    said.send(Event::Starting).unwrap();
    said.send(Event::Started(Program::Excel, Some(PROCESS)))
        .unwrap();
    said.send(Event::Converting(0)).unwrap();
    let mut watched = Watched {
        events,
        stopped: Arc::new(AtomicBool::new(true)),
        ours: None,
    };
    assert!(!watched.finishes_within(Duration::ZERO));
    assert_eq!(watched.ours, Some((Program::Excel, PROCESS)));

    // A program that the user had open is nobody's to end.
    said.send(Event::Starting).unwrap();
    said.send(Event::Started(Program::PowerPoint, None))
        .unwrap();
    said.send(Event::Finished(Err(Stop::Cancelled))).unwrap();
    assert!(watched.finishes_within(Duration::ZERO));
    assert_eq!(watched.ours, None);
}

#[test]
fn each_kind_of_file_goes_to_its_program() {
    let text = Kind::Document(Document::Text);
    assert_eq!(program_for(text, Wanted::Pdf), Some(Program::Word));
    assert_eq!(
        program_for(Kind::Document(Document::Sheet), Wanted::Pdf),
        Some(Program::Excel)
    );
    assert_eq!(
        program_for(Kind::Document(Document::Slides), Wanted::Pdf),
        Some(Program::PowerPoint)
    );
    assert_eq!(program_for(Kind::Pdf, Wanted::Word), Some(Program::Word));
    assert_eq!(program_for(Kind::Pdf, Wanted::Pdf), None);
    assert_eq!(program_for(text, Wanted::Word), None);
    assert_eq!(program_for(Kind::Video, Wanted::Pdf), None);
}
