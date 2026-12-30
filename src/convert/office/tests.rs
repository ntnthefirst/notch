//! The engine against an Office that is played by a script. The real
//! one is never started here. The script is in [`super::played`].

use std::fs;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc;
use std::time::Instant;

use super::driver::Event;
use super::played::{Bench, Gate, LONG, PROCESS, Played, SHORT};
use super::watch::Stage;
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

    // Office was given copies, never the files themselves.
    let room = bench.scratch.path().join("room");
    let opened = bench.played.opened();
    assert_eq!(opened.len(), 4);
    assert!(opened.iter().all(|path| path.starts_with(&room)));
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
    bench.wait_for_empty_room();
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
    bench.wait_for_empty_room();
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

/// An Office of which every start hangs.
fn stuck(process: Option<u32>) -> Arc<Played> {
    let mut played = Played::new(process);
    Arc::get_mut(&mut played).unwrap().hangs_at_start = true;
    played
}

/// Runs a job on `a.docx` and cancels it once the program was started.
fn cancelled_at_start(bench: &Bench) -> Result<Vec<PathBuf>, Stop> {
    let engine = bench.engine(vec![bench.file("a.docx")], Wanted::Pdf);
    let task = Task::alone();
    thread::scope(|scope| {
        scope.spawn(|| {
            bench.played.wait_for("start Word");
            task.cancel();
        });
        engine.run(&task)
    })
}

#[test]
fn an_office_that_hangs_while_it_starts_is_ended() {
    let bench = Bench::new("office-stuck", stuck(Some(PROCESS))).impatient_to_start();
    let outcome = bench.to_pdf(&["a.docx"]);
    assert_eq!(outcome, Err(Stop::Failed(Text::ConvertOfficeBusy)));
    let ended = format!("end Word {PROCESS}");
    assert_eq!(bench.played.log(), ["start Word", &ended]);
    assert_eq!(bench.files(), ["a.docx"]);
    assert!(bench.room_is_empty());
}

#[test]
fn joining_an_open_office_that_does_not_answer_ends_nothing() {
    let bench = Bench::new("office-stuck-joined", stuck(None)).impatient_to_start();
    let outcome = bench.to_pdf(&["a.pptx"]);
    assert_eq!(outcome, Err(Stop::Failed(Text::ConvertOfficeBusy)));
    assert_eq!(bench.played.log(), ["start PowerPoint"]);

    // Once it answers it is let go, and nothing is opened in it.
    bench.played.open_gate(Gate::Answered);
    bench.played.wait_for("quit PowerPoint");
    bench.wait_for_empty_room();
    assert!(bench.played.opened().is_empty());
}

#[test]
fn an_office_that_is_cancelled_while_it_starts_quits_once_it_runs() {
    let bench = Bench::new("office-stuck-cancel", stuck(Some(PROCESS))).graceless();
    assert_eq!(cancelled_at_start(&bench), Err(Stop::Cancelled));
    assert_eq!(bench.played.log(), ["start Word"]);
    bench.played.open_gate(Gate::Answered);
    bench.played.wait_for("quit Word");
    bench.wait_for_empty_room();
    assert_eq!(bench.played.log(), ["start Word", "quit Word"]);
}

#[test]
fn an_office_that_is_cancelled_and_never_starts_is_ended_later() {
    let bench = Bench::new("office-stuck-left", stuck(Some(PROCESS)));
    let bench = bench.graceless().impatient_to_start();
    assert_eq!(cancelled_at_start(&bench), Err(Stop::Cancelled));
    bench.played.wait_for(&format!("end Word {PROCESS}"));
    bench.wait_for_empty_room();
    assert_eq!(bench.files(), ["a.docx"]);
}

#[test]
fn an_office_the_user_works_in_by_now_is_not_waited_for() {
    let mut played = Played::new(Some(PROCESS));
    Arc::get_mut(&mut played).unwrap().used = true;
    let bench = Bench::new("office-used", played).impatient();
    let started = Instant::now();
    let outcome = bench.to_pdf(&["hang.docx"]);
    assert_eq!(outcome, Err(Stop::Failed(Text::ConvertOfficeBusy)));
    // The bench would give one that was ended all this time to go.
    assert!(started.elapsed() < LONG);
    bench.played.open_gate(Gate::Answered);
    bench.played.wait_for("quit Word");
    bench.wait_for_empty_room();
}

#[test]
fn what_was_said_just_before_the_stop_is_not_missed() {
    // The driver had said all of this before the watch looked up and
    // stopped it. The program that hangs is still known as ours.
    let bench = Bench::new("office-said", Played::new(Some(PROCESS)));
    let job = bench.engine(Vec::new(), Wanted::Pdf);
    let (said, events) = mpsc::channel();
    let stopped = Arc::new(AtomicBool::new(true));
    let mut watched = Watched::new(events, stopped, job.office, job.patience);
    let started = |program, process| Event::Started(program, process);
    said.send(Event::Starting(Program::Excel, Vec::new()))
        .unwrap();
    said.send(started(Program::Excel, Some(PROCESS))).unwrap();
    said.send(Event::Converting(0)).unwrap();
    assert!(!watched.finishes_within(Duration::ZERO));
    assert_eq!(watched.stage, Stage::Running(Program::Excel, Some(PROCESS)));

    // So is one that is only just being started, with what ran before.
    said.send(Event::Starting(Program::PowerPoint, vec![7]))
        .unwrap();
    assert!(!watched.finishes_within(Duration::ZERO));
    let starting = Stage::Starting(Program::PowerPoint, vec![7]);
    assert_eq!(watched.stage, starting);

    // A program that the user had open is nobody's to end.
    said.send(started(Program::PowerPoint, None)).unwrap();
    said.send(Event::Finished(Err(Stop::Cancelled))).unwrap();
    assert!(watched.finishes_within(Duration::ZERO));
    assert_eq!(watched.stage, Stage::Running(Program::PowerPoint, None));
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
