use super::*;
use crate::strings::Lang;

const JPEG: Kind = Kind::Picture(Some(ImageFormat::Jpeg));
const PNG: Kind = Kind::Picture(Some(ImageFormat::Png));
const HEIC: Kind = Kind::Picture(None);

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
    assert_eq!(targets(&[], &[]), Vec::new());
}

#[test]
fn one_picture_offers_the_other_formats_and_never_its_own() {
    assert_eq!(
        targets(&[PNG], &[]),
        [
            picture(ImageFormat::Jpeg),
            Target::PicturesToPdf,
            picture(ImageFormat::Tiff),
            picture(ImageFormat::Bmp),
            picture(ImageFormat::Gif),
            Target::Zip,
        ]
    );
    assert_eq!(targets(&[JPEG], &[])[0], picture(ImageFormat::Png));
    assert!(!targets(&[JPEG], &[]).contains(&picture(ImageFormat::Jpeg)));
}

#[test]
fn a_picture_that_cannot_be_written_offers_every_format() {
    assert_eq!(
        targets(&[HEIC], &[]),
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
    let offered = targets(&[JPEG, PNG, JPEG], &[]);
    assert_eq!(offered[0], Target::PicturesToPdf);
    // A format is offered as long as one picture is not in it yet.
    assert!(offered.contains(&picture(ImageFormat::Jpeg)));
    assert!(offered.contains(&picture(ImageFormat::Png)));
    assert_eq!(offered.last(), Some(&Target::Zip));

    let all_jpeg = targets(&[JPEG, JPEG], &[]);
    assert!(!all_jpeg.contains(&picture(ImageFormat::Jpeg)));
    assert_eq!(
        all_jpeg[..2],
        [Target::PicturesToPdf, picture(ImageFormat::Png)]
    );
}

#[test]
fn one_pdf_becomes_pictures_or_is_split() {
    assert_eq!(
        targets(&[Kind::Pdf], &[]),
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
        targets(&[Kind::Pdf, Kind::Pdf], &[]),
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
    assert_eq!(targets(&[Kind::Other], &[]), [Target::Zip]);
    assert_eq!(targets(&[Kind::Pdf, JPEG], &[]), [Target::Zip]);
    assert_eq!(targets(&[PNG, Kind::Other, PNG], &[]), [Target::Zip]);
}

#[test]
fn what_was_chosen_more_often_comes_first() {
    let habits = used(&[("zip", 2), ("gif", 9), ("merge-pdf", 50), ("tiff", 2)]);
    assert_eq!(
        targets(&[PNG], &habits),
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
    assert_eq!(targets(&[Kind::Other], &habits), [Target::Zip]);
}

#[test]
fn every_target_has_its_own_key_and_a_label() {
    let mut all: Vec<Target> = Vec::new();
    for inputs in [&[HEIC][..], &[Kind::Pdf], &[Kind::Pdf, Kind::Pdf]] {
        for target in targets(inputs, &[]) {
            if !all.contains(&target) {
                all.push(target);
            }
        }
    }
    assert_eq!(all.len(), 11);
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
