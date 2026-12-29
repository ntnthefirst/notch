//! The picture engine against real files, made in the test.

use std::fs;
use std::path::Path;

use super::*;
use crate::convert::job::{Job, Outcome};
use crate::platform::scratch::Scratch;
use crate::platform::wic::testing::{Sample, read, write};

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// A picture with some detail, in the given format.
fn picture(path: &Path, container: Container, (width, height): (u32, u32)) {
    let mut bgra = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let value = x.wrapping_mul(2_654_435_761).wrapping_add(y * 40_503) >> 13;
            bgra.extend([value as u8, (value >> 3) as u8, (x * 3) as u8, 255]);
        }
    }
    write(path, &Sample::new(container, (width, height), &bgra));
}

fn run(engine: &Pictures) -> Result<Vec<PathBuf>, Stop> {
    engine.run(&Task::alone())
}

#[test]
fn a_picture_becomes_a_new_file_beside_the_original() {
    let scratch = Scratch::new("picture-one");
    let folder = scratch.path().to_owned();
    let source = folder.join("holiday.png");
    picture(&source, Container::Png, (40, 30));
    let before = fs::read(&source).unwrap();

    let task = Task::alone();
    let engine = Pictures::new(vec![source.clone()], ImageFormat::Jpeg);
    let made = engine.run(&task).unwrap();
    assert_eq!(made, [folder.join("holiday.jpg")]);
    assert_eq!(names(&folder), ["holiday.jpg", "holiday.png"]);
    assert_eq!(read(&made[0]).size, (40, 30));
    assert_eq!(task.reached(), 1.0);
    // The original is exactly what it was.
    assert!(fs::read(&source).unwrap() == before);
}

#[test]
fn every_format_can_be_written() {
    let scratch = Scratch::new("picture-formats");
    let folder = scratch.path().to_owned();
    let source = folder.join("source.png");
    picture(&source, Container::Png, (24, 16));
    let formats = [
        ImageFormat::Jpeg,
        ImageFormat::Bmp,
        ImageFormat::Tiff,
        ImageFormat::Gif,
    ];
    for format in formats {
        let made = run(&Pictures::new(vec![source.clone()], format)).unwrap();
        let expected = folder.join(format!("source.{}", format.extension()));
        assert_eq!(made, [expected]);
        assert_eq!(read(&made[0]).size, (24, 16));
        assert_eq!(
            crate::convert::kind_of(&made[0]),
            Kind::Picture(Some(format))
        );
    }
}

#[test]
fn several_pictures_each_land_beside_their_own_original() {
    let scratch = Scratch::new("picture-several");
    let folder = scratch.path().to_owned();
    let (here, there) = (folder.join("here"), folder.join("there"));
    fs::create_dir_all(&here).unwrap();
    fs::create_dir_all(&there).unwrap();
    let inputs = vec![here.join("a.png"), there.join("b.bmp"), here.join("c.jpg")];
    picture(&inputs[0], Container::Png, (8, 8));
    picture(&inputs[1], Container::Bmp, (8, 8));
    picture(&inputs[2], Container::Jpeg, (8, 8));

    let made = run(&Pictures::new(inputs, ImageFormat::Jpeg)).unwrap();
    // The one that is a JPEG already is left out.
    assert_eq!(made, [here.join("a.jpg"), there.join("b.jpg")]);
    assert_eq!(names(&here), ["a.jpg", "a.png", "c.jpg"]);
    assert_eq!(names(&there), ["b.bmp", "b.jpg"]);
}

#[test]
fn an_existing_file_is_never_overwritten() {
    let scratch = Scratch::new("picture-taken");
    let folder = scratch.path().to_owned();
    let source = folder.join("scan.png");
    picture(&source, Container::Png, (8, 8));
    fs::write(folder.join("scan.jpg"), "not a picture, but mine").unwrap();

    let made = run(&Pictures::new(vec![source], ImageFormat::Jpeg)).unwrap();
    assert_eq!(made, [folder.join("scan (2).jpg")]);
    let old = fs::read_to_string(folder.join("scan.jpg")).unwrap();
    assert_eq!(old, "not a picture, but mine");
}

#[test]
fn a_failure_halfway_leaves_nothing_behind() {
    let scratch = Scratch::new("picture-halfway");
    let folder = scratch.path().to_owned();
    let good = folder.join("good.png");
    picture(&good, Container::Png, (8, 8));
    let bad = folder.join("bad.png");
    fs::write(&bad, "these are words, not pixels").unwrap();

    let engine = Pictures::new(vec![good, bad], ImageFormat::Jpeg);
    assert_eq!(run(&engine), Err(Stop::Failed(Text::ConvertPictureUnknown)));
    assert_eq!(names(&folder), ["bad.png", "good.png"]);
}

#[test]
fn a_missing_file_and_no_file_are_said_plainly() {
    let scratch = Scratch::new("picture-missing");
    let folder = scratch.path().to_owned();
    let missing = Pictures::new(vec![folder.join("gone.png")], ImageFormat::Jpeg);
    assert_eq!(run(&missing), Err(Stop::Failed(Text::ConvertCannotRead)));
    let none = Pictures::new(Vec::new(), ImageFormat::Jpeg);
    assert_eq!(run(&none), Err(Stop::Failed(Text::ConvertNothing)));

    // A picture that is in the format already is nothing to convert.
    let same = folder.join("same.png");
    picture(&same, Container::Png, (8, 8));
    let engine = Pictures::new(vec![same], ImageFormat::Png);
    assert_eq!(run(&engine), Err(Stop::Failed(Text::ConvertNothing)));
    assert_eq!(names(&folder), ["same.png"]);
}

#[test]
fn a_cancelled_conversion_leaves_nothing_behind() {
    let scratch = Scratch::new("picture-cancelled");
    let folder = scratch.path().to_owned();
    let source = folder.join("large.png");
    picture(&source, Container::Png, (700, 700));

    let task = Task::alone();
    task.cancel();
    let engine = Pictures::new(vec![source.clone()], ImageFormat::Tiff);
    assert_eq!(engine.run(&task), Err(Stop::Cancelled));
    assert_eq!(names(&folder), ["large.png"]);

    // Cancelled while the pixels are being written, through a real job
    // that is dropped as soon as it has made some progress.
    let moving = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let job = {
        let moving = std::sync::Arc::clone(&moving);
        let engine = Pictures::new(vec![source], ImageFormat::Tiff);
        let seen = move || moving.store(true, std::sync::atomic::Ordering::Relaxed);
        Job::start(Box::new(engine), seen)
    };
    while !moving.load(std::sync::atomic::Ordering::Relaxed) {
        std::thread::yield_now();
    }
    job.cancel();
    let outcome = job.wait();
    if outcome == Outcome::Cancelled {
        assert_eq!(names(&folder), ["large.png"]);
    } else {
        // It was done before the cancel arrived.
        assert_eq!(outcome, Outcome::Done(vec![folder.join("large.tiff")]));
    }
}

#[test]
fn pictures_can_be_made_smaller_on_the_way() {
    let scratch = Scratch::new("picture-smaller");
    let folder = scratch.path().to_owned();
    let source = folder.join("wide.png");
    picture(&source, Container::Png, (200, 100));

    let smaller = Pictures::new(vec![source.clone()], ImageFormat::Png).fit_within(50, 50);
    let made = run(&smaller).unwrap();
    // The same format is fine when the picture changes size.
    assert_eq!(made, [folder.join("wide (2).png")]);
    assert_eq!(read(&made[0]).size, (50, 25));
}

#[test]
fn the_quality_decides_the_size_of_a_jpeg() {
    let scratch = Scratch::new("picture-quality");
    let folder = scratch.path().to_owned();
    let source = folder.join("detail.png");
    picture(&source, Container::Png, (120, 120));
    let size = |percent| {
        let engine = Pictures::new(vec![source.clone()], ImageFormat::Jpeg).quality(percent);
        let made = run(&engine).unwrap();
        fs::metadata(&made[0]).unwrap().len()
    };
    let (low, high) = (size(25), size(95));
    assert!(low * 2 < high, "{low} {high}");
}

#[test]
fn a_job_reports_what_it_made() {
    let scratch = Scratch::new("picture-job");
    let folder = scratch.path().to_owned();
    let source = folder.join("photo.bmp");
    picture(&source, Container::Bmp, (16, 16));
    let engine = Pictures::new(vec![source], ImageFormat::Png);
    let job = Job::start(Box::new(engine), || {});
    assert_eq!(job.wait(), Outcome::Done(vec![folder.join("photo.png")]));
}

#[test]
fn files_are_told_apart_by_what_is_in_them() {
    let scratch = Scratch::new("picture-kind");
    let folder = scratch.path().to_owned();
    let disguised = folder.join("really-a-jpeg.png");
    picture(&disguised, Container::Jpeg, (8, 8));
    let kind = crate::convert::kind_of(&disguised);
    assert_eq!(kind, Kind::Picture(Some(ImageFormat::Jpeg)));
    assert_eq!(crate::convert::kind_of(&folder), Kind::Other);
    let missing = crate::convert::kind_of(&folder.join("gone.pdf"));
    assert_eq!(missing, Kind::Pdf);

    // Converting it to PNG is real work, whatever its name says.
    let made = run(&Pictures::new(vec![disguised], ImageFormat::Png)).unwrap();
    assert_eq!(made, [folder.join("really-a-jpeg (2).png")]);
}
