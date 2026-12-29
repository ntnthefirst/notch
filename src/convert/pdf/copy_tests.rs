//! Merging and splitting PDFs that were put together by hand, checked
//! by reading the results back.

use std::fs;
use std::path::{Path, PathBuf};

use super::document::Document;
use super::merge::Merge;
use super::object::Object;
use super::pages;
use super::split::Split;
use super::testing::{Sample, label, labels};
use crate::convert::job::{Engine, Job, Outcome, Stop, Task};
use crate::platform::scratch::Scratch;
use crate::strings::{Lang, Text};

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Two files, laid out in the two ways a PDF can be.
fn two_files(folder: &Path) -> Vec<PathBuf> {
    let (letter, numbers) = (folder.join("letter.pdf"), folder.join("numbers.pdf"));
    fs::write(&letter, Sample::with_pages(&["a", "b", "c"]).as_text()).unwrap();
    fs::write(&numbers, Sample::with_pages(&["one", "two"]).as_streams()).unwrap();
    vec![letter, numbers]
}

fn merge(inputs: Vec<PathBuf>) -> Result<Vec<PathBuf>, Stop> {
    Merge::new(inputs, Lang::En).run(&Task::alone())
}

fn split(input: &Path) -> Result<Vec<PathBuf>, Stop> {
    Split::new(vec![input.to_owned()]).run(&Task::alone())
}

/// How many objects a file made by this program holds.
fn object_count(file: &[u8]) -> usize {
    let text = String::from_utf8_lossy(file).into_owned();
    let table = text.rfind("xref\n0 ").unwrap();
    let size: usize = text[table + 7..].lines().next().unwrap().parse().unwrap();
    assert_eq!(text.matches(" 0 obj\n").count(), size - 1);
    size - 1
}

#[test]
fn merged_files_hold_all_pages_in_order() {
    let scratch = Scratch::new("pdf-merge");
    let folder = scratch.path().to_owned();
    let inputs = two_files(&folder);
    let before: Vec<Vec<u8>> = inputs
        .iter()
        .map(|input| fs::read(input).unwrap())
        .collect();

    let task = Task::alone();
    let made = Merge::new(inputs.clone(), Lang::En).run(&task).unwrap();
    assert_eq!(made, [folder.join("Merged.pdf")]);
    assert_eq!(task.reached(), 1.0);
    let merged = fs::read(&made[0]).unwrap();
    assert_eq!(labels(&merged), ["a", "b", "c", "one", "two"]);
    // The two objects that tie the pages together, and for each file its
    // font and per page the page, what it shows and its link. The groups
    // and the loose lengths of the originals stay behind.
    assert_eq!(object_count(&merged), 2 + (1 + 3 * 3) + (1 + 2 * 3));

    // The originals are what they were, and a second result gets a name
    // of its own, in the language asked for.
    let after: Vec<Vec<u8>> = inputs
        .iter()
        .map(|input| fs::read(input).unwrap())
        .collect();
    assert!(before == after);
    let again = Merge::new(inputs, Lang::Nl).run(&Task::alone()).unwrap();
    assert_eq!(again, [folder.join("Samengevoegd.pdf")]);
    assert_eq!(
        merge(two_files(&folder)).unwrap(),
        [folder.join("Merged (2).pdf")]
    );
}

#[test]
fn a_copied_page_says_itself_what_its_groups_gave_it() {
    let scratch = Scratch::new("pdf-merge-page");
    let folder = scratch.path().to_owned();
    let made = merge(two_files(&folder)).unwrap();
    let document = Document::new(fs::read(&made[0]).unwrap()).unwrap();
    let found = pages::read(&document).unwrap();
    assert_eq!(found.frame.len(), 2 + 5);
    let heights = [400, 600, 400, 400, 600];
    for (index, page) in found.pages.iter().enumerate() {
        // Nothing comes from a group any more.
        assert_eq!(page.inherited.entries().count(), 0);
        let Object::Dict(dict) = document.load(page.number).unwrap() else {
            panic!("a page that is no table");
        };
        let Some(Object::Array(size)) = dict.get("MediaBox") else {
            panic!("a page without a size");
        };
        assert_eq!(size[3], Object::Integer(heights[index]));
        let resources = document.resolve(dict.get("Resources").unwrap()).unwrap();
        let fonts = resources
            .as_dict()
            .unwrap()
            .get("Font")
            .unwrap()
            .as_dict()
            .unwrap();
        let font = document.resolve(fonts.get("F1").unwrap()).unwrap();
        assert!(
            font.as_dict()
                .unwrap()
                .get("BaseFont")
                .unwrap()
                .is_name("Helvetica")
        );
        assert!(dict.get("Type").unwrap().is_name("Page"));
        assert!(
            found
                .frame
                .contains(&dict.get("Parent").unwrap().as_reference().unwrap())
        );
    }
}

/// The page a page links to, as the text that page shows.
fn link_target(document: &Document, found: &pages::Pages, index: usize) -> Option<String> {
    let page = document.load(found.pages[index].number).unwrap();
    let links = page.as_dict().unwrap().get("Annots").unwrap();
    let Object::Array(links) = document.resolve(links).unwrap() else {
        panic!("links that are no list");
    };
    let link = document.resolve(&links[0]).unwrap();
    let link = link.as_dict().unwrap();
    // A link knows the page it is on.
    assert_eq!(
        link.get("P"),
        Some(&Object::Reference(found.pages[index].number))
    );
    let Some(Object::Array(target)) = link.get("Dest") else {
        panic!("a link without a target");
    };
    assert!(target[1].is_name("Fit"));
    let number = target[0].as_reference()?;
    let page = found
        .pages
        .iter()
        .find(|page| page.number == number)
        .unwrap();
    Some(label(document, page))
}

#[test]
fn links_between_pages_follow_the_pages() {
    let scratch = Scratch::new("pdf-merge-links");
    let folder = scratch.path().to_owned();
    let made = merge(two_files(&folder)).unwrap();
    let document = Document::new(fs::read(&made[0]).unwrap()).unwrap();
    let found = pages::read(&document).unwrap();
    // Every page links to the next one of its own file, the last to the
    // first.
    let targets: Vec<_> = (0..5)
        .map(|index| link_target(&document, &found, index))
        .collect();
    let expected = ["b", "c", "a", "two", "one"].map(|label| Some(label.to_owned()));
    assert_eq!(targets, expected);
}

#[test]
fn a_file_can_be_merged_with_itself() {
    let scratch = Scratch::new("pdf-merge-twice");
    let folder = scratch.path().to_owned();
    let inputs = two_files(&folder);
    let made = merge(vec![inputs[1].clone(), inputs[1].clone()]).unwrap();
    assert_eq!(
        labels(&fs::read(&made[0]).unwrap()),
        ["one", "two", "one", "two"]
    );
}

#[test]
fn a_split_file_gives_a_file_for_every_page() {
    let scratch = Scratch::new("pdf-split");
    let folder = scratch.path().to_owned();
    for (name, file) in [
        ("text", Sample::with_pages(&["a", "b", "c"]).as_text()),
        ("streams", Sample::with_pages(&["a", "b", "c"]).as_streams()),
    ] {
        let source = folder.join(format!("{name}.pdf"));
        fs::write(&source, &file).unwrap();
        let task = Task::alone();
        let made = Split::new(vec![source.clone()]).run(&task).unwrap();
        assert_eq!(made, [folder.join(name)]);
        assert_eq!(task.reached(), 1.0);
        let expected =
            ["a", "b", "c"].map(|label| (label, format!("{name}-{}.pdf", label_index(label))));
        assert_eq!(names(&made[0]), expected.clone().map(|(_, file)| file));
        for (index, (label, part)) in expected.iter().enumerate() {
            let part = fs::read(made[0].join(part)).unwrap();
            assert_eq!(labels(&part), [*label]);
            // Both tying objects, the page, what it shows, its link and
            // its font: the other pages did not come along.
            assert_eq!(object_count(&part), 6);
            let document = Document::new(part).unwrap();
            let found = pages::read(&document).unwrap();
            // The link to another page now leads nowhere.
            assert_eq!(link_target(&document, &found, 0), None);
            let page = document.load(found.pages[0].number).unwrap();
            let Some(Object::Array(size)) = page.as_dict().unwrap().get("MediaBox") else {
                panic!("a page without a size");
            };
            assert_eq!(size[3], Object::Integer(if index == 1 { 600 } else { 400 }));
        }
        assert!(fs::read(&source).unwrap() == file);
    }
    assert_eq!(
        names(&folder),
        ["streams", "streams.pdf", "text", "text.pdf"]
    );
}

fn label_index(label: &str) -> usize {
    ["a", "b", "c"]
        .iter()
        .position(|known| *known == label)
        .unwrap()
        + 1
}

#[test]
fn split_and_merged_again_is_the_same_file_to_a_reader() {
    let scratch = Scratch::new("pdf-round-trip");
    let folder = scratch.path().to_owned();
    let source = folder.join("book.pdf");
    let labelled: Vec<String> = (1..=12).map(|page| format!("page {page}")).collect();
    let labelled: Vec<&str> = labelled.iter().map(String::as_str).collect();
    fs::write(&source, Sample::with_pages(&labelled).as_streams()).unwrap();

    let parts = split(&source).unwrap();
    let files = names(&parts[0]);
    // Numbered with a zero in front, so that they sort in page order.
    assert_eq!(files[0], "book-01.pdf");
    assert_eq!(files[11], "book-12.pdf");
    let inputs = files.iter().map(|file| parts[0].join(file)).collect();
    let merged = merge(inputs).unwrap();
    assert_eq!(merged, [parts[0].join("Merged.pdf")]);
    assert_eq!(labels(&fs::read(&merged[0]).unwrap()), labelled);

    // A second split goes beside the first.
    assert_eq!(split(&source).unwrap(), [folder.join("book (2)")]);
}

#[test]
fn a_file_that_cannot_be_used_stops_everything_and_leaves_nothing() {
    let scratch = Scratch::new("pdf-refused");
    let folder = scratch.path().to_owned();
    let good = two_files(&folder);
    let mut locked = Sample::with_pages(&["x", "y"]);
    locked.trailer_extra = "/Encrypt << /Filter /Standard >>".to_owned();
    let whole = Sample::with_pages(&["x", "y"]).as_text();
    let cases = [
        ("locked.pdf", locked.as_text(), Text::ConvertPdfLocked),
        (
            "locked-streams.pdf",
            locked.as_streams(),
            Text::ConvertPdfLocked,
        ),
        (
            "half.pdf",
            whole[..whole.len() / 2].to_vec(),
            Text::ConvertPdfDamaged,
        ),
        (
            "words.pdf",
            b"not a PDF at all".to_vec(),
            Text::ConvertPdfDamaged,
        ),
    ];
    for (name, file, reason) in cases {
        let bad = folder.join(name);
        fs::write(&bad, file).unwrap();
        let inputs = vec![good[0].clone(), bad.clone(), good[1].clone()];
        assert_eq!(merge(inputs), Err(Stop::Failed(reason)), "{name}");
        assert_eq!(split(&bad), Err(Stop::Failed(reason)), "{name}");
        fs::remove_file(&bad).unwrap();
        assert_eq!(names(&folder), ["letter.pdf", "numbers.pdf"], "{name}");
    }
    let missing = folder.join("gone.pdf");
    let inputs = vec![good[0].clone(), missing.clone()];
    assert_eq!(merge(inputs), Err(Stop::Failed(Text::ConvertCannotRead)));
    assert_eq!(split(&missing), Err(Stop::Failed(Text::ConvertCannotRead)));
    assert_eq!(names(&folder), ["letter.pdf", "numbers.pdf"]);
}

#[test]
fn a_page_whose_parts_are_damaged_stops_the_copy() {
    let scratch = Scratch::new("pdf-damaged-inside");
    let folder = scratch.path().to_owned();
    let mut sample = Sample::with_pages(&["x", "y"]);
    // The font of the pages is not something that can be read.
    sample.set(4, "<< /Type /Font /Broken [ >>");
    let bad = folder.join("bad.pdf");
    fs::write(&bad, sample.as_text()).unwrap();
    let good = folder.join("good.pdf");
    fs::write(&good, Sample::with_pages(&["a"]).as_text()).unwrap();

    let damaged = Err(Stop::Failed(Text::ConvertPdfDamaged));
    assert_eq!(merge(vec![good, bad.clone()]), damaged);
    assert_eq!(split(&bad), damaged);
    assert_eq!(names(&folder), ["bad.pdf", "good.pdf"]);
}

#[test]
fn too_little_to_do_is_said_plainly() {
    let scratch = Scratch::new("pdf-too-little");
    let folder = scratch.path().to_owned();
    let inputs = two_files(&folder);
    assert_eq!(merge(Vec::new()), Err(Stop::Failed(Text::ConvertNothing)));
    assert_eq!(
        merge(vec![inputs[0].clone()]),
        Err(Stop::Failed(Text::ConvertNothing))
    );
    let single = folder.join("single.pdf");
    fs::write(&single, Sample::with_pages(&["only"]).as_text()).unwrap();
    assert_eq!(split(&single), Err(Stop::Failed(Text::ConvertPdfOnePage)));
    let none = Split::new(Vec::new()).run(&Task::alone());
    assert_eq!(none, Err(Stop::Failed(Text::ConvertNothing)));
    // Of several files none is split when one of them cannot be.
    let several = Split::new(vec![inputs[0].clone(), single.clone()]).run(&Task::alone());
    assert_eq!(several, Err(Stop::Failed(Text::ConvertPdfOnePage)));
    assert_eq!(names(&folder), ["letter.pdf", "numbers.pdf", "single.pdf"]);
    let several = Split::new(inputs.clone()).run(&Task::alone()).unwrap();
    assert_eq!(several, [folder.join("letter"), folder.join("numbers")]);
    assert_eq!(names(&several[1]), ["numbers-1.pdf", "numbers-2.pdf"]);
}

#[test]
fn a_cancelled_job_leaves_nothing_behind() {
    let scratch = Scratch::new("pdf-cancelled");
    let folder = scratch.path().to_owned();
    let inputs = two_files(&folder);
    let task = Task::alone();
    task.cancel();
    assert_eq!(
        Merge::new(inputs.clone(), Lang::En).run(&task),
        Err(Stop::Cancelled)
    );
    assert_eq!(
        Split::new(vec![inputs[0].clone()]).run(&task),
        Err(Stop::Cancelled)
    );
    assert_eq!(names(&folder), ["letter.pdf", "numbers.pdf"]);

    // And as real jobs they report what they made.
    let job = Job::start(Box::new(Split::new(vec![inputs[0].clone()])), || {});
    assert_eq!(job.wait(), Outcome::Done(vec![folder.join("letter")]));
    let job = Job::start(Box::new(Merge::new(inputs, Lang::En)), || {});
    assert_eq!(job.wait(), Outcome::Done(vec![folder.join("Merged.pdf")]));
}
