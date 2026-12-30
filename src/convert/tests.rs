//! From files to targets to results, the way a page of the app will
//! use the converter.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::format::{AudioFormat, ImageFormat, Kind, PageFormat};
use super::job::{Engine, Job, Outcome};
use super::plan::{self, Abilities, Target};
use super::zip::testing::tar;
use super::{abilities, engine, kind_of, libre};
use crate::platform::alone::alone;
use crate::platform::office::{Program, installed};
use crate::platform::scratch::Scratch;
use crate::platform::transcode::testing::Clip;
use crate::platform::wic::Container;
use crate::platform::wic::testing::{Sample, write};
use crate::strings::{Lang, Text};

fn picture(path: &Path, container: Container) {
    let pixels: Vec<u8> = (0..16 * 16).flat_map(|_| [40, 90, 200, 255]).collect();
    write(path, &Sample::new(container, (16, 16), &pixels));
}

/// The engine for a target, with a played `tar.exe`.
fn engine_for(target: Target, inputs: Vec<PathBuf>) -> Box<dyn Engine> {
    engine(target, inputs, Lang::En, Arc::new(tar()))
}

/// Runs a target as a job and returns what it made.
fn made(target: Target, inputs: &[PathBuf]) -> Vec<PathBuf> {
    let job = Job::start(engine_for(target, inputs.to_vec()), || {});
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

    let targets = plan::targets(&kinds, &[], &Abilities::default());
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
    let test = concat!(module_path!(), "::everything_offered_for_pdfs_can_be_made");
    alone(test, || {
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

        let both = plan::targets(&kinds, &[], &Abilities::default());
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
        let one = plan::targets(&[kind_of(&merged)], &[], &Abilities::default());
        assert!(
            one.contains(&Target::SplitPdf) && one.contains(&Target::PdfPages(PageFormat::Png))
        );
        let parts = made(Target::SplitPdf, &[merged]);
        assert_eq!(file_names(&parts), ["Merged"]);
        assert_eq!(fs::read_dir(&parts[0]).unwrap().count(), 4);
    });
}

/// What this PC can do with sound and video. The office programs are
/// left out: no test may ever start one.
fn media_abilities() -> Abilities {
    Abilities {
        text_pdf: false,
        sheet_pdf: false,
        slides_pdf: false,
        pdf_word: false,
        ..abilities()
    }
}

#[test]
fn everything_offered_for_sound_and_video_can_be_made() {
    let scratch = Scratch::new("convert-media");
    let can = media_abilities();
    let tone = scratch.path().join("tone.wav");
    Clip::sound().write_wav(&tone);
    let kind = kind_of(&tone);
    assert_eq!(kind, Kind::Audio(Some(AudioFormat::Wav)));
    for target in plan::targets(&[kind], &[], &can) {
        let Target::Audio(format) = target else {
            assert_eq!(target, Target::Zip);
            continue;
        };
        assert_ne!(format, AudioFormat::Wav);
        let result = made(target, std::slice::from_ref(&tone)).remove(0);
        assert_eq!(kind_of(&result), Kind::Audio(Some(format)));
    }

    let clip = scratch.path().join("clip.avi");
    Clip::video(64, 48).write_avi(&clip);
    assert_eq!(kind_of(&clip), Kind::Video);
    for target in plan::targets(&[Kind::Video], &[], &can) {
        let result = match target {
            Target::Zip => continue,
            _ => made(target, std::slice::from_ref(&clip)).remove(0),
        };
        let expected = match target {
            Target::Video => Kind::Video,
            Target::Sound(format) => Kind::Audio(Some(format)),
            other => panic!("{other:?} for a video"),
        };
        assert_eq!(kind_of(&result), expected, "{target:?}");
    }
}

#[test]
fn what_this_pc_can_do_follows_from_what_is_installed() {
    let can = abilities();
    // Nothing is started to find out, and the answer holds together.
    let libre = libre::installed().is_some();
    assert_eq!(can.text_pdf, libre || installed(Program::Word));
    assert_eq!(can.sheet_pdf, libre || installed(Program::Excel));
    assert_eq!(can.slides_pdf, libre || installed(Program::PowerPoint));
    assert_eq!(can.pdf_word, can.text_pdf);
    assert!(!can.mp4 || can.m4a);
    assert!(can.wav || !(can.mp3 || can.m4a || can.flac));
}

#[test]
fn a_document_target_without_a_document_says_so_and_starts_nothing() {
    let scratch = Scratch::new("convert-documents");
    let notes = scratch.path().join("notes.txt");
    fs::write(&notes, "nothing an office program is needed for").unwrap();
    for target in [Target::DocumentPdf, Target::PdfToWord] {
        let job = Job::start(engine_for(target, vec![notes.clone()]), || {});
        assert_eq!(job.wait(), Outcome::Failed(Text::ConvertNothing));
    }
    assert_eq!(fs::read_dir(scratch.path()).unwrap().count(), 1);
}
