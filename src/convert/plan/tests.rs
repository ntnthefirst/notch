use super::*;
use crate::strings::Lang;

const JPEG: Kind = Kind::Picture(Some(ImageFormat::Jpeg));
const PNG: Kind = Kind::Picture(Some(ImageFormat::Png));
const HEIC: Kind = Kind::Picture(None);
const MP3: Kind = Kind::Audio(Some(AudioFormat::Mp3));
const WORD: Kind = Kind::Document(Document::Text);
const EXCEL: Kind = Kind::Document(Document::Sheet);

/// A PC with nothing but Windows on it, and one that has it all.
const PLAIN: Abilities = Abilities {
    mp4: false,
    mp3: false,
    m4a: false,
    wav: false,
    flac: false,
    text_pdf: false,
    sheet_pdf: false,
    slides_pdf: false,
    pdf_word: false,
};
const FULL: Abilities = Abilities {
    mp4: true,
    mp3: true,
    m4a: true,
    wav: true,
    flac: true,
    text_pdf: true,
    sheet_pdf: true,
    slides_pdf: true,
    pdf_word: true,
};

fn picture(format: ImageFormat) -> Target {
    Target::Picture(format)
}

fn used(entries: &[(&str, u32)]) -> Vec<Used> {
    let entry = |(name, uses): &(&str, u32)| Used {
        name: (*name).to_owned(),
        uses: *uses,
    };
    entries.iter().map(entry).collect()
}

#[test]
fn nothing_can_be_made_from_nothing() {
    assert_eq!(targets(&[], &[], &PLAIN), Vec::new());
}

#[test]
fn one_picture_offers_the_other_formats_and_never_its_own() {
    assert_eq!(
        targets(&[PNG], &[], &PLAIN),
        [
            picture(ImageFormat::Jpeg),
            Target::PicturesToPdf,
            picture(ImageFormat::Tiff),
            picture(ImageFormat::Bmp),
            picture(ImageFormat::Gif),
            Target::Zip,
        ]
    );
    assert_eq!(targets(&[JPEG], &[], &PLAIN)[0], picture(ImageFormat::Png));
    assert!(!targets(&[JPEG], &[], &PLAIN).contains(&picture(ImageFormat::Jpeg)));
}

#[test]
fn a_picture_that_cannot_be_written_offers_every_format() {
    assert_eq!(
        targets(&[HEIC], &[], &PLAIN),
        [
            picture(ImageFormat::Jpeg),
            picture(ImageFormat::Png),
            Target::PicturesToPdf,
            picture(ImageFormat::Tiff),
            picture(ImageFormat::Bmp),
            picture(ImageFormat::Gif),
            Target::Zip,
        ]
    );
}

#[test]
fn several_pictures_are_first_of_all_one_pdf() {
    let offered = targets(&[JPEG, PNG, JPEG], &[], &PLAIN);
    assert_eq!(offered[0], Target::PicturesToPdf);
    // A format is offered as long as one picture is not in it yet.
    assert!(offered.contains(&picture(ImageFormat::Jpeg)));
    assert!(offered.contains(&picture(ImageFormat::Png)));
    assert_eq!(offered.last(), Some(&Target::Zip));

    let all_jpeg = targets(&[JPEG, JPEG], &[], &PLAIN);
    assert!(!all_jpeg.contains(&picture(ImageFormat::Jpeg)));
    assert_eq!(
        all_jpeg[..2],
        [Target::PicturesToPdf, picture(ImageFormat::Png)]
    );
}

#[test]
fn one_pdf_becomes_pictures_or_is_split() {
    assert_eq!(
        targets(&[Kind::Pdf], &[], &PLAIN),
        [
            Target::PdfPages(PageFormat::Jpeg),
            Target::PdfPages(PageFormat::Png),
            Target::SplitPdf,
            Target::Zip,
        ]
    );
}

#[test]
fn several_pdfs_are_first_of_all_merged() {
    assert_eq!(
        targets(&[Kind::Pdf, Kind::Pdf], &[], &PLAIN),
        [
            Target::MergePdf,
            Target::PdfPages(PageFormat::Jpeg),
            Target::PdfPages(PageFormat::Png),
            Target::Zip,
        ]
    );
}

#[test]
fn anything_else_and_any_mix_can_only_be_zipped() {
    assert_eq!(targets(&[Kind::Other], &[], &PLAIN), [Target::Zip]);
    assert_eq!(targets(&[Kind::Pdf, JPEG], &[], &PLAIN), [Target::Zip]);
    assert_eq!(
        targets(&[PNG, Kind::Other, PNG], &[], &PLAIN),
        [Target::Zip]
    );
}

#[test]
fn what_was_chosen_more_often_comes_first() {
    let habits = used(&[("zip", 2), ("gif", 9), ("merge-pdf", 50), ("tiff", 2)]);
    assert_eq!(
        targets(&[PNG], &habits, &PLAIN),
        [
            picture(ImageFormat::Gif),
            // Equal uses keep the order they had.
            picture(ImageFormat::Tiff),
            Target::Zip,
            picture(ImageFormat::Jpeg),
            Target::PicturesToPdf,
            picture(ImageFormat::Bmp),
        ]
    );
    // A habit for something these files cannot become changes nothing.
    assert_eq!(targets(&[Kind::Other], &habits, &PLAIN), [Target::Zip]);
}

#[test]
fn sound_becomes_the_formats_the_pc_can_write_and_never_its_own() {
    let audio = Target::Audio;
    assert_eq!(
        targets(&[MP3], &[], &FULL),
        [
            audio(AudioFormat::M4a),
            audio(AudioFormat::Wav),
            audio(AudioFormat::Flac),
            Target::Zip,
        ]
    );
    assert_eq!(
        targets(&[Kind::Audio(None), MP3], &[], &FULL)[0],
        audio(AudioFormat::Mp3)
    );
    // An encoder that is missing takes its format away.
    let no_flac = Abilities {
        flac: false,
        mp3: false,
        ..FULL
    };
    assert_eq!(
        targets(&[Kind::Audio(None)], &[], &no_flac),
        [
            audio(AudioFormat::M4a),
            audio(AudioFormat::Wav),
            Target::Zip
        ]
    );
    assert_eq!(targets(&[MP3], &[], &PLAIN), [Target::Zip]);
}

#[test]
fn video_becomes_mp4_or_only_its_sound() {
    let sound = Target::Sound;
    assert_eq!(
        targets(&[Kind::Video, Kind::Video], &[], &FULL),
        [
            Target::Video,
            sound(AudioFormat::Mp3),
            sound(AudioFormat::M4a),
            sound(AudioFormat::Wav),
            sound(AudioFormat::Flac),
            Target::Zip,
        ]
    );
    let no_video = Abilities { mp4: false, ..FULL };
    assert_eq!(
        targets(&[Kind::Video], &[], &no_video)[0],
        sound(AudioFormat::Mp3)
    );
    assert_eq!(targets(&[Kind::Video], &[], &PLAIN), [Target::Zip]);
    assert_eq!(targets(&[Kind::Video, MP3], &[], &FULL), [Target::Zip]);
}

#[test]
fn office_documents_become_a_pdf_when_a_program_for_them_is_there() {
    assert_eq!(
        targets(&[WORD, EXCEL], &[], &FULL),
        [Target::DocumentPdf, Target::Zip]
    );
    assert_eq!(missing(&[WORD, EXCEL], &FULL), None);
    // One kind without its program leaves nothing to offer for the lot.
    let no_excel = Abilities {
        sheet_pdf: false,
        ..FULL
    };
    assert_eq!(targets(&[WORD, EXCEL], &[], &no_excel), [Target::Zip]);
    assert_eq!(
        targets(&[WORD], &[], &no_excel),
        [Target::DocumentPdf, Target::Zip]
    );
    assert_eq!(
        missing(&[WORD, EXCEL], &no_excel),
        Some(Text::ConvertPdfNeedsOffice)
    );
    assert_eq!(missing(&[WORD], &PLAIN), Some(Text::ConvertPdfNeedsOffice));
    // The sentence is only for documents.
    assert_eq!(missing(&[], &PLAIN), None);
    assert_eq!(missing(&[MP3], &PLAIN), None);
    assert_eq!(missing(&[WORD, Kind::Pdf], &PLAIN), None);
}

#[test]
fn a_pdf_becomes_a_word_document_only_with_a_program_for_it() {
    let one = targets(&[Kind::Pdf], &[], &FULL);
    assert_eq!(one.len(), 5);
    assert_eq!(one[3], Target::PdfToWord);
    let many = targets(&[Kind::Pdf, Kind::Pdf], &[], &FULL);
    assert_eq!(many[0], Target::MergePdf);
    assert!(many.contains(&Target::PdfToWord));
    assert!(!targets(&[Kind::Pdf], &[], &PLAIN).contains(&Target::PdfToWord));
}

#[test]
fn a_pc_without_extras_is_the_default() {
    assert_eq!(Abilities::default(), PLAIN);
}

#[test]
fn every_target_has_its_own_key_and_a_label() {
    let mut all: Vec<Target> = Vec::new();
    let sets: [&[Kind]; 6] = [
        &[HEIC],
        &[Kind::Pdf],
        &[Kind::Pdf, Kind::Pdf],
        &[Kind::Audio(None)],
        &[Kind::Video],
        &[WORD],
    ];
    for inputs in sets {
        for target in targets(inputs, &[], &FULL) {
            if !all.contains(&target) {
                all.push(target);
            }
        }
    }
    assert_eq!(all.len(), 22);
    for (index, target) in all.iter().enumerate() {
        let key = target.key();
        assert!(all[..index].iter().all(|other| other.key() != key), "{key}");
        // The counters only remember names in this plain form.
        assert_eq!(crate::smart::app::name(key).as_deref(), Some(key));
        assert!(!target.label().get(Lang::Nl).is_empty());
    }
}

#[test]
fn names_count_up_until_one_is_free() {
    assert_eq!(numbered("report", "pdf", 1), "report.pdf");
    assert_eq!(numbered("report", "pdf", 2), "report (2).pdf");
    assert_eq!(numbered("report", "", 3), "report (3)");

    let taken = ["report.pdf", "report (2).pdf", "report (4).pdf"];
    let is_taken = |name: &str| taken.contains(&name);
    assert_eq!(
        free_name("report", "pdf", is_taken).as_deref(),
        Some("report (3).pdf")
    );
    assert_eq!(
        free_name("other", "pdf", is_taken).as_deref(),
        Some("other.pdf")
    );
    // A name that already ends in a number keeps it.
    assert_eq!(
        free_name("report (2)", "pdf", is_taken).as_deref(),
        Some("report (2) (2).pdf")
    );
    assert_eq!(free_name("report", "pdf", |_| true), None);
}

#[test]
fn numbered_parts_sort_in_order() {
    assert_eq!(part_name("scan", 1, 9, "png"), "scan-1.png");
    assert_eq!(part_name("scan", 7, 12, "png"), "scan-07.png");
    assert_eq!(part_name("scan", 12, 12, "pdf"), "scan-12.pdf");
    assert_eq!(part_name("scan", 3, 1000, "jpg"), "scan-0003.jpg");
}
