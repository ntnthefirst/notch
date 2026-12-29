//! From files to targets to results, the way a page of the app will
//! use the converter.

use std::fs;
use std::path::{Path, PathBuf};

use super::format::{ImageFormat, Kind, PageFormat};
use super::job::{Job, Outcome};
use super::plan::{self, Target};
use super::{engine, kind_of};
use crate::platform::scratch::Scratch;
use crate::platform::wic::Container;
use crate::platform::wic::testing::{Sample, write};
use crate::strings::Lang;

fn picture(path: &Path, container: Container) {
    let pixels: Vec<u8> = (0..16 * 16).flat_map(|_| [40, 90, 200, 255]).collect();
    write(path, &Sample::new(container, (16, 16), &pixels));
}

/// Runs a target as a job and returns what it made.
fn made(target: Target, inputs: &[PathBuf]) -> Vec<PathBuf> {
    let job = Job::start(engine(target, inputs.to_vec(), Lang::En), || {});
    match job.wait() {
        Outcome::Done(made) => made,
        other => panic!("{target:?}: {other:?}"),
    }
}

fn file_names(made: &[PathBuf]) -> Vec<String> {
    let name = |path: &PathBuf| path.file_name().unwrap().to_string_lossy().into_owned();
    made.iter().map(name).collect()
}

#[test]
fn everything_offered_for_pictures_can_be_made() {
    let scratch = Scratch::new("convert-pictures");
    let folder = scratch.path().to_owned();
    let inputs = [folder.join("one.png"), folder.join("two.jpg")];
    picture(&inputs[0], Container::Png);
    picture(&inputs[1], Container::Jpeg);
    let kinds: Vec<Kind> = inputs.iter().map(|input| kind_of(input)).collect();
    let jpeg = Kind::Picture(Some(ImageFormat::Jpeg));
    assert_eq!(kinds, [Kind::Picture(Some(ImageFormat::Png)), jpeg]);

    let targets = plan::targets(&kinds, &[]);
    assert_eq!(targets[0], Target::PicturesToPdf);
    assert_eq!(targets.len(), 7);
    for target in targets {
        let results = made(target, &inputs);
        let expected: &[&str] = match target {
            Target::PicturesToPdf => &["one.pdf"],
            // The picture that has the format already is left out.
            Target::Picture(ImageFormat::Jpeg) => &["one.jpg"],
            Target::Picture(ImageFormat::Png) => &["two.png"],
            Target::Picture(ImageFormat::Tiff) => &["one.tiff", "two.tiff"],
            Target::Picture(ImageFormat::Bmp) => &["one.bmp", "two.bmp"],
            Target::Picture(ImageFormat::Gif) => &["one.gif", "two.gif"],
            Target::Zip => &["one.zip"],
            other => panic!("{other:?} for pictures"),
        };
        assert_eq!(file_names(&results), expected, "{target:?}");
        match target {
            Target::Picture(format) => {
                assert_eq!(kind_of(&results[0]), Kind::Picture(Some(format)));
            }
            Target::PicturesToPdf => assert_eq!(kind_of(&results[0]), Kind::Pdf),
            _ => {}
        }
    }
}

#[test]
fn everything_offered_for_pdfs_can_be_made() {
    let scratch = Scratch::new("convert-pdfs");
    let folder = scratch.path().to_owned();
    // The PDFs are made from pictures first, by the converter itself.
    let mut inputs = Vec::new();
    for name in ["first", "second"] {
        let pictures = [
            folder.join(format!("{name}-a.png")),
            folder.join(format!("{name}-b.png")),
        ];
        pictures
            .iter()
            .for_each(|path| picture(path, Container::Png));
        let pdf = made(Target::PicturesToPdf, &pictures).remove(0);
        pictures
            .iter()
            .for_each(|path| fs::remove_file(path).unwrap());
        inputs.push(pdf);
    }
    assert_eq!(file_names(&inputs), ["first-a.pdf", "second-a.pdf"]);
    let kinds: Vec<Kind> = inputs.iter().map(|input| kind_of(input)).collect();
    assert_eq!(kinds, [Kind::Pdf, Kind::Pdf]);

    let both = plan::targets(&kinds, &[]);
    assert_eq!(both[0], Target::MergePdf);
    for target in both {
        let results = file_names(&made(target, &inputs));
        let expected: &[&str] = match target {
            Target::MergePdf => &["Merged.pdf"],
            Target::PdfPages(_) if results[0].contains('(') => &["first-a (2)", "second-a (2)"],
            Target::PdfPages(_) => &["first-a", "second-a"],
            Target::Zip => &["first-a.zip"],
            other => panic!("{other:?} for PDFs"),
        };
        assert_eq!(results, expected, "{target:?}");
    }
    // The pages of both PDFs were drawn once as JPEG and once as PNG.
    let drawn = |folder: &Path| fs::read_dir(folder).unwrap().count();
    assert_eq!(
        drawn(&folder.join("first-a")) + drawn(&folder.join("first-a (2)")),
        4
    );

    let merged = folder.join("Merged.pdf");
    let one = plan::targets(&[kind_of(&merged)], &[]);
    assert!(one.contains(&Target::SplitPdf) && one.contains(&Target::PdfPages(PageFormat::Png)));
    let parts = made(Target::SplitPdf, &[merged]);
    assert_eq!(file_names(&parts), ["Merged"]);
    assert_eq!(fs::read_dir(&parts[0]).unwrap().count(), 4);
}
