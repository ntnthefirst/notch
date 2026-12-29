//! Pictures into a PDF, with real pictures made in the test and the
//! result read back.

use std::fs;
use std::path::{Path, PathBuf};

use windows::Win32::Graphics::Imaging::GUID_WICPixelFormat8bppGray;

use super::document::Document;
use super::images::PicturesToPdf;
use super::object::{Dict, Object};
use super::pages;
use crate::convert::job::{Engine, Job, Outcome, Stop, Task};
use crate::platform::scratch::Scratch;
use crate::platform::wic::Container;
use crate::platform::wic::testing::{Sample, Seen, profile_path, read, write};
use crate::strings::Text;

const BLUE: [u8; 4] = [255, 0, 0, 255];
const RED: [u8; 4] = [0, 0, 255, 255];

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Blue on the left half and red on the right.
fn halves((width, height): (u32, u32)) -> Vec<u8> {
    let colour = |x: u32| if x < width / 2 { BLUE } else { RED };
    (0..height)
        .flat_map(|_| (0..width).flat_map(colour))
        .collect()
}

fn picture(path: &Path, container: Container, size: (u32, u32), change: impl Fn(&mut Sample)) {
    let pixels = halves(size);
    let mut sample = Sample::new(container, size, &pixels);
    change(&mut sample);
    write(path, &sample);
}

/// A page of a PDF made here: its size, the facts of its picture, and
/// the picture itself as a decoder sees it.
struct Shown {
    size: (f64, f64),
    facts: Dict,
    jpeg: Vec<u8>,
    picture: Seen,
    profile: Option<Vec<u8>>,
}

fn shown(pdf: &Path) -> Vec<Shown> {
    let document = Document::new(fs::read(pdf).unwrap()).unwrap();
    let found = pages::read(&document).unwrap();
    let mut shown = Vec::new();
    for (index, page) in found.pages.iter().enumerate() {
        let page = document.load(page.number).unwrap();
        let page = page.as_dict().unwrap();
        let Some(Object::Array(corners)) = page.get("MediaBox") else {
            panic!("a page without a size");
        };
        let side = |corner: &Object| match corner {
            Object::Real(text) => text.parse::<f64>().unwrap(),
            other => panic!("{other:?}"),
        };
        let resources = page.get("Resources").unwrap().as_dict().unwrap();
        let pictures = resources.get("XObject").unwrap().as_dict().unwrap();
        let Object::Stream(facts, bytes) = document.resolve(pictures.get("Im0").unwrap()).unwrap()
        else {
            panic!("a picture that is no stream");
        };
        let jpeg = document.bytes(bytes).to_vec();
        let file = pdf.with_extension(format!("page{index}.jpg"));
        fs::write(&file, &jpeg).unwrap();
        let picture = read(&file);
        fs::remove_file(&file).unwrap();
        let profile = match facts.get("ColorSpace") {
            Some(Object::Array(parts)) => match document.resolve(&parts[1]).unwrap() {
                Object::Stream(_, bytes) => Some(document.bytes(bytes).to_vec()),
                other => panic!("{other:?}"),
            },
            _ => None,
        };
        shown.push(Shown {
            size: (side(&corners[2]), side(&corners[3])),
            facts,
            jpeg,
            picture,
            profile,
        });
    }
    shown
}

fn close(a: [u8; 4], b: [u8; 4]) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 8)
}

fn run(inputs: Vec<PathBuf>) -> Result<Vec<PathBuf>, Stop> {
    PicturesToPdf::new(inputs).run(&Task::alone())
}

#[test]
fn every_picture_becomes_a_page_of_its_own_size() {
    let scratch = Scratch::new("pdf-images");
    let folder = scratch.path().to_owned();
    let inputs = vec![
        folder.join("scan.png"),
        folder.join("photo.jpg"),
        folder.join("turned.jpg"),
        folder.join("print.tiff"),
    ];
    picture(&inputs[0], Container::Png, (192, 96), |_| {});
    picture(&inputs[1], Container::Jpeg, (64, 48), |_| {});
    picture(&inputs[2], Container::Jpeg, (64, 32), |sample| {
        sample.tag = Some(6)
    });
    picture(&inputs[3], Container::Tiff, (600, 300), |sample| {
        sample.dpi = Some(300.0)
    });
    let photo = fs::read(&inputs[1]).unwrap();

    let task = Task::alone();
    let made = PicturesToPdf::new(inputs.clone()).run(&task).unwrap();
    // Beside the first picture and named after it.
    assert_eq!(made, [folder.join("scan.pdf")]);
    assert_eq!(task.reached(), 1.0);
    let pages = shown(&made[0]);
    assert_eq!(pages.len(), 4);

    // A picture without a resolution is taken as one for a screen.
    assert_eq!(pages[0].size, (144.0, 72.0));
    assert_eq!(pages[0].picture.size, (192, 96));
    assert!(close(pages[0].picture.pixel(20, 48), BLUE));
    assert!(close(pages[0].picture.pixel(170, 48), RED));
    assert!(
        pages[0]
            .facts
            .get("ColorSpace")
            .unwrap()
            .is_name("DeviceRGB")
    );
    assert_eq!(pages[0].facts.get("Width"), Some(&Object::Integer(192)));
    assert_eq!(pages[0].facts.get("Height"), Some(&Object::Integer(96)));

    // A JPEG goes in byte for byte.
    assert!(pages[1].jpeg == photo);
    assert_eq!(pages[1].size, (48.0, 36.0));

    // A turned one is stood upright first: blue was left, and is on top.
    assert!(pages[2].jpeg != fs::read(&inputs[2]).unwrap());
    assert_eq!(pages[2].picture.size, (32, 64));
    assert_eq!(pages[2].size, (24.0, 48.0));
    assert!(close(pages[2].picture.pixel(16, 8), BLUE));
    assert!(close(pages[2].picture.pixel(16, 56), RED));

    // 600 dots at 300 to the inch are two inches of paper.
    assert_eq!(pages[3].size, (144.0, 72.0));
    assert_eq!(pages[3].picture.size, (600, 300));
    assert_eq!(names(&folder).len(), 5);
}

#[test]
fn grey_stays_grey_and_see_through_turns_white() {
    let scratch = Scratch::new("pdf-images-kinds");
    let folder = scratch.path().to_owned();
    let (grey, glass) = (folder.join("grey.png"), folder.join("glass.png"));
    picture(&grey, Container::Png, (32, 32), |sample| {
        sample.format = Some(GUID_WICPixelFormat8bppGray);
    });
    let clear: Vec<u8> = (0..32 * 32).flat_map(|_| [0, 255, 0, 0]).collect();
    write(&glass, &Sample::new(Container::Png, (32, 32), &clear));

    let made = run(vec![grey, glass]).unwrap();
    let pages = shown(&made[0]);
    assert!(
        pages[0]
            .facts
            .get("ColorSpace")
            .unwrap()
            .is_name("DeviceGray")
    );
    assert_eq!(pages[0].picture.format, GUID_WICPixelFormat8bppGray);
    assert!(
        pages[1]
            .facts
            .get("ColorSpace")
            .unwrap()
            .is_name("DeviceRGB")
    );
    assert!(close(pages[1].picture.pixel(16, 16), [255; 4]));
}

#[test]
fn the_colour_profile_of_a_picture_comes_along() {
    let scratch = Scratch::new("pdf-images-profile");
    let folder = scratch.path().to_owned();
    let inputs = vec![
        folder.join("a.tiff"),
        folder.join("b.tiff"),
        folder.join("c.png"),
    ];
    picture(&inputs[0], Container::Tiff, (16, 16), |sample| {
        sample.profile = true
    });
    picture(&inputs[1], Container::Tiff, (16, 16), |sample| {
        sample.profile = true
    });
    picture(&inputs[2], Container::Png, (16, 16), |_| {});
    let made = run(inputs).unwrap();
    let pages = shown(&made[0]);
    let profile = fs::read(profile_path()).unwrap();
    assert!(pages[0].profile.as_ref() == Some(&profile));
    assert!(pages[1].profile.as_ref() == Some(&profile));
    assert!(pages[2].profile.is_none());
    // Two pictures, one copy of the profile they share.
    let file = fs::read(&made[0]).unwrap();
    let copies = file
        .windows(9)
        .filter(|bytes| bytes == b"/ICCBased")
        .count();
    let streams = file
        .windows(12)
        .filter(|bytes| bytes == b"/N 3/Alterna")
        .count();
    assert_eq!((copies, streams), (2, 1));
}

#[test]
fn a_picture_that_cannot_be_read_leaves_nothing_behind() {
    let scratch = Scratch::new("pdf-images-refused");
    let folder = scratch.path().to_owned();
    let good = folder.join("good.png");
    picture(&good, Container::Png, (8, 8), |_| {});
    let words = folder.join("words.png");
    fs::write(&words, "these are words, not pixels").unwrap();

    let unknown = Err(Stop::Failed(Text::ConvertPictureUnknown));
    assert_eq!(run(vec![good.clone(), words]), unknown);
    let gone = Err(Stop::Failed(Text::ConvertCannotRead));
    assert_eq!(run(vec![good.clone(), folder.join("gone.png")]), gone);
    assert_eq!(run(Vec::new()), Err(Stop::Failed(Text::ConvertNothing)));
    let task = Task::alone();
    task.cancel();
    assert_eq!(
        PicturesToPdf::new(vec![good.clone()]).run(&task),
        Err(Stop::Cancelled)
    );
    assert_eq!(names(&folder), ["good.png", "words.png"]);

    // A name that is taken is left alone.
    fs::write(folder.join("good.pdf"), "mine").unwrap();
    let job = Job::start(Box::new(PicturesToPdf::new(vec![good])), || {});
    assert_eq!(job.wait(), Outcome::Done(vec![folder.join("good (2).pdf")]));
    assert_eq!(fs::read_to_string(folder.join("good.pdf")).unwrap(), "mine");
}
