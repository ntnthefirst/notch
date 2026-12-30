//! Drawing pages with the reader of Windows. That reader is also the
//! independent judge of the PDFs this program writes: what it opens and
//! draws correctly is a sound file.

use std::fs;
use std::path::{Path, PathBuf};

use windows::Win32::Graphics::Imaging::GUID_WICPixelFormat8bppGray;

use super::images::PicturesToPdf;
use super::merge::Merge;
use super::render::{PdfToImages, pixels};
use super::split::Split;
use super::testing::Sample;
use crate::convert::format::{ImageFormat, Kind, PageFormat};
use crate::convert::job::{Engine, Job, Outcome, Stop, Task};
use crate::convert::kind_of;
use crate::platform::alone::alone;
use crate::platform::com::{Apartment, Threading};
use crate::platform::pdf::Pdf;
use crate::platform::scratch::Scratch;
use crate::platform::wic::Container;
use crate::platform::wic::testing::{self, Seen, read};
use crate::strings::{Lang, Text};

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn draw(inputs: Vec<PathBuf>, format: PageFormat) -> Result<Vec<PathBuf>, Stop> {
    PdfToImages::new(inputs, format).run(&Task::alone())
}

/// A PDF with one page per label, each showing its label as text.
fn pdf(path: &Path, labels: &[&str]) {
    fs::write(path, Sample::with_pages(labels).as_text()).unwrap();
}

/// How many pages Windows finds, and the size of each in points.
fn as_windows_sees(path: &Path) -> Vec<(u32, u32)> {
    let _com = Apartment::enter(Threading::Multi).unwrap();
    let pdf = Pdf::open(path).unwrap();
    let points = |units: f64| (units * 72.0 / 96.0).round() as u32;
    let size = |page| pdf.page_size(page).unwrap();
    (0..pdf.page_count().unwrap())
        .map(|page| (points(size(page).0), points(size(page).1)))
        .collect()
}

/// Whether a drawn page shows writing: mostly white, with some dark.
fn shows_text(page: &Seen) -> bool {
    let dark = page
        .bgra
        .chunks(4)
        .filter(|pixel| pixel[..3].iter().all(|&part| part < 96))
        .count();
    let white = page
        .bgra
        .chunks(4)
        .filter(|pixel| pixel[..3].iter().all(|&part| part > 240))
        .count();
    let all = page.bgra.len() / 4;
    dark > 20 && white > all * 9 / 10
}

/// Windows draws to the pixel it likes best, which can be one or two
/// away from the size asked for.
fn about(size: (u32, u32), wanted: (u32, u32)) -> bool {
    size.0.abs_diff(wanted.0) <= 2 && size.1.abs_diff(wanted.1) <= 2
}

#[test]
fn pages_are_drawn_sharp_but_not_without_end() {
    // A sheet of A4 is 8.27 by 11.69 inch.
    assert_eq!(pixels((793.7, 1122.5)), (1240, 1754));
    assert_eq!(pixels((96.0, 192.0)), (150, 300));
    // The longest side is held back, and the shape kept.
    assert_eq!(pixels((96_000.0, 48_000.0)), (8_192, 4_096));
    assert_eq!(pixels((0.0, 0.0)), (1, 1));
    assert_eq!(pixels((f64::NAN, 96.0)), (1, 150));
}

#[test]
fn a_pdf_of_one_page_becomes_one_picture_beside_it() {
    let test = concat!(
        module_path!(),
        "::a_pdf_of_one_page_becomes_one_picture_beside_it"
    );
    alone(test, || {
        let scratch = Scratch::new("pdf-draw-one");
        let folder = scratch.path().to_owned();
        let source = folder.join("note.pdf");
        pdf(&source, &["Hello"]);
        let before = fs::read(&source).unwrap();

        let task = Task::alone();
        let made = PdfToImages::new(vec![source.clone()], PageFormat::Png)
            .run(&task)
            .unwrap();
        assert_eq!(made, [folder.join("note.png")]);
        assert_eq!(task.reached(), 1.0);
        assert_eq!(kind_of(&made[0]), Kind::Picture(Some(ImageFormat::Png)));
        let page = read(&made[0]);
        // 300 by 400 points at 150 dots per inch.
        assert!(about(page.size, (625, 833)), "{:?}", page.size);
        assert!(shows_text(&page));

        let made = draw(vec![source.clone()], PageFormat::Jpeg).unwrap();
        assert_eq!(made, [folder.join("note.jpg")]);
        assert_eq!(kind_of(&made[0]), Kind::Picture(Some(ImageFormat::Jpeg)));
        assert!(shows_text(&read(&made[0])));
        // A second time, the first result stays what it is.
        assert_eq!(
            draw(vec![source.clone()], PageFormat::Png).unwrap(),
            [folder.join("note (2).png")]
        );
        assert!(fs::read(&source).unwrap() == before);
    });
}

#[test]
fn a_pdf_of_more_pages_becomes_a_folder_of_pictures() {
    let test = concat!(
        module_path!(),
        "::a_pdf_of_more_pages_becomes_a_folder_of_pictures"
    );
    alone(test, || {
        let scratch = Scratch::new("pdf-draw-many");
        let folder = scratch.path().to_owned();
        let (book, note) = (folder.join("book.pdf"), folder.join("note.pdf"));
        pdf(&book, &["one", "two", "three"]);
        pdf(&note, &["single"]);

        let made = draw(vec![book, note], PageFormat::Png).unwrap();
        assert_eq!(made, [folder.join("book"), folder.join("note.png")]);
        assert_eq!(names(&made[0]), ["book-1.png", "book-2.png", "book-3.png"]);
        // The second page has a size of its own: 500 by 600 points.
        assert!(about(read(&made[0].join("book-1.png")).size, (625, 833)));
        assert!(about(read(&made[0].join("book-2.png")).size, (1042, 1250)));
        for name in names(&made[0]) {
            assert!(shows_text(&read(&made[0].join(name))));
        }
    });
}

#[test]
fn a_file_windows_cannot_open_leaves_nothing_behind() {
    let test = concat!(
        module_path!(),
        "::a_file_windows_cannot_open_leaves_nothing_behind"
    );
    alone(test, || {
        let scratch = Scratch::new("pdf-draw-refused");
        let folder = scratch.path().to_owned();
        let good = folder.join("good.pdf");
        pdf(&good, &["one", "two"]);
        let words = folder.join("words.pdf");
        fs::write(&words, "these are words, not a PDF").unwrap();

        let refused = Err(Stop::Failed(Text::ConvertPdfNoView));
        assert_eq!(draw(vec![good.clone(), words], PageFormat::Png), refused);
        let gone = Err(Stop::Failed(Text::ConvertCannotRead));
        assert_eq!(
            draw(vec![good.clone(), folder.join("gone.pdf")], PageFormat::Png),
            gone
        );
        assert_eq!(
            draw(Vec::new(), PageFormat::Png),
            Err(Stop::Failed(Text::ConvertNothing))
        );
        let task = Task::alone();
        task.cancel();
        let cancelled = PdfToImages::new(vec![good.clone()], PageFormat::Png).run(&task);
        assert_eq!(cancelled, Err(Stop::Cancelled));
        assert_eq!(names(&folder), ["good.pdf", "words.pdf"]);

        let job = Job::start(
            Box::new(PdfToImages::new(vec![good], PageFormat::Jpeg)),
            || {},
        );
        assert_eq!(job.wait(), Outcome::Done(vec![folder.join("good")]));
        assert_eq!(names(&folder.join("good")), ["good-1.jpg", "good-2.jpg"]);
    });
}

#[test]
fn windows_reads_merged_and_split_files_as_they_were_meant() {
    let test = concat!(
        module_path!(),
        "::windows_reads_merged_and_split_files_as_they_were_meant"
    );
    alone(test, || {
        let scratch = Scratch::new("pdf-judge-copies");
        let folder = scratch.path().to_owned();
        let (letter, numbers) = (folder.join("letter.pdf"), folder.join("numbers.pdf"));
        fs::write(&letter, Sample::with_pages(&["a", "b", "c"]).as_text()).unwrap();
        fs::write(&numbers, Sample::with_pages(&["one", "two"]).as_streams()).unwrap();
        // Windows agrees with the samples themselves, packed or not.
        assert_eq!(
            as_windows_sees(&letter),
            [(300, 400), (500, 600), (300, 400)]
        );
        assert_eq!(as_windows_sees(&numbers), [(300, 400), (500, 600)]);

        let merged = Merge::new(vec![letter.clone(), numbers], Lang::En)
            .run(&Task::alone())
            .unwrap();
        let sizes = [(300, 400), (500, 600), (300, 400), (300, 400), (500, 600)];
        assert_eq!(as_windows_sees(&merged[0]), sizes);
        let drawn = draw(merged, PageFormat::Png).unwrap();
        assert_eq!(names(&drawn[0]).len(), 5);
        for name in names(&drawn[0]) {
            // The text is there, so the font and the contents came along.
            assert!(shows_text(&read(&drawn[0].join(&name))), "{name}");
        }

        let parts = Split::new(vec![letter]).run(&Task::alone()).unwrap();
        for (name, size) in names(&parts[0])
            .iter()
            .zip([(300, 400), (500, 600), (300, 400)])
        {
            let part = parts[0].join(name);
            assert_eq!(as_windows_sees(&part), [size], "{name}");
            let drawn = draw(vec![part], PageFormat::Png).unwrap();
            assert!(shows_text(&read(&drawn[0])), "{name}");
        }
    });
}

const BLUE: [u8; 4] = [255, 0, 0, 255];
const RED: [u8; 4] = [0, 0, 255, 255];

/// Three pictures: one wide, blue on the left and red on the right; the
/// same stored lying down with a tag that says to stand it up; and one
/// in plain grey.
fn three_pictures(folder: &Path) -> Vec<PathBuf> {
    let halves = |(width, height): (u32, u32)| -> Vec<u8> {
        let colour = move |x: u32| if x < width / 2 { BLUE } else { RED };
        let row = move |_| (0..width).flat_map(colour);
        (0..height).flat_map(row).collect()
    };
    let inputs = ["wide.png", "turned.jpg", "grey.png"].map(|name| folder.join(name));
    let pixels = halves((192, 96));
    let wide = testing::Sample::new(Container::Png, (192, 96), &pixels);
    testing::write(&inputs[0], &wide);
    let pixels = halves((96, 48));
    let mut turned = testing::Sample::new(Container::Jpeg, (96, 48), &pixels);
    turned.tag = Some(6);
    testing::write(&inputs[1], &turned);
    let pixels: Vec<u8> = (0..96 * 96).flat_map(|_| [128, 128, 128, 255]).collect();
    let mut grey = testing::Sample::new(Container::Png, (96, 96), &pixels);
    grey.format = Some(GUID_WICPixelFormat8bppGray);
    testing::write(&inputs[2], &grey);
    inputs.to_vec()
}

#[test]
fn windows_shows_the_pictures_of_a_pdf_made_from_pictures() {
    let test = concat!(
        module_path!(),
        "::windows_shows_the_pictures_of_a_pdf_made_from_pictures"
    );
    alone(test, || {
        let scratch = Scratch::new("pdf-judge-pictures");
        let inputs = three_pictures(scratch.path());
        let (blue, red) = (BLUE, RED);
        let made = PicturesToPdf::new(inputs).run(&Task::alone()).unwrap();
        assert_eq!(as_windows_sees(&made[0]), [(144, 72), (36, 72), (72, 72)]);
        let drawn = draw(made, PageFormat::Png).unwrap();
        let close = |a: [u8; 4], b: [u8; 4]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 10);

        let wide = read(&drawn[0].join("wide-1.png"));
        assert!(about(wide.size, (300, 150)), "{:?}", wide.size);
        assert!(close(wide.pixel(40, 75), blue), "{:?}", wide.pixel(40, 75));
        assert!(close(wide.pixel(260, 75), red), "{:?}", wide.pixel(260, 75));
        // The picture fills the page to its edges, and is not upside down.
        assert!(close(wide.pixel(3, 3), blue) && close(wide.pixel(294, 144), red));

        let turned = read(&drawn[0].join("wide-2.png"));
        assert!(about(turned.size, (75, 150)), "{:?}", turned.size);
        assert!(
            close(turned.pixel(37, 20), blue),
            "{:?}",
            turned.pixel(37, 20)
        );
        assert!(
            close(turned.pixel(37, 130), red),
            "{:?}",
            turned.pixel(37, 130)
        );

        let grey = read(&drawn[0].join("wide-3.png"));
        assert!(
            close(grey.pixel(70, 70), [128, 128, 128, 255]),
            "{:?}",
            grey.pixel(70, 70)
        );
    });
}
