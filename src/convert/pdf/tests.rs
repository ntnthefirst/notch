//! Reading PDFs that were put together by hand.

use super::document::Document;
use super::object::{Bad, Object};
use super::pages;
use super::testing::{Sample, labels, page_number, saved_again};
use crate::theme::convert::PDF_MAX_DEPTH;

const LABELS: [&str; 3] = ["first", "second", "third"];

fn layouts(sample: &Sample) -> [(&'static str, Vec<u8>); 3] {
    [
        ("text", sample.as_text()),
        ("streams", sample.as_streams()),
        ("hybrid", sample.as_hybrid()),
    ]
}

fn problem(file: Vec<u8>) -> Option<Bad> {
    let document = match Document::new(file) {
        Ok(document) => document,
        Err(bad) => return Some(bad),
    };
    pages::read(&document).err()
}

#[test]
fn pages_are_found_in_order_however_the_file_is_laid_out() {
    for (layout, file) in layouts(&Sample::with_pages(&LABELS)) {
        assert_eq!(labels(&file), LABELS, "{layout}");
    }
    assert_eq!(labels(&Sample::with_pages(&["only"]).as_text()), ["only"]);
}

#[test]
fn a_page_knows_what_its_groups_give_it() {
    for (layout, file) in layouts(&Sample::with_pages(&LABELS)) {
        let document = Document::new(file).unwrap();
        let found = pages::read(&document).unwrap();
        let numbers: Vec<u32> = found.pages.iter().map(|page| page.number).collect();
        assert_eq!(
            numbers,
            [page_number(0), page_number(1), page_number(2)],
            "{layout}"
        );
        for page in &found.pages {
            let size = page.inherited.get("MediaBox").unwrap();
            let Object::Array(size) = size else {
                panic!("{size:?}")
            };
            assert_eq!(size[3], Object::Integer(400), "{layout}");
            assert!(
                page.inherited
                    .get("Resources")
                    .unwrap()
                    .as_dict()
                    .unwrap()
                    .has("Font")
            );
            assert!(!page.inherited.has("Rotate"));
        }
        // The first object, both groups and the pages, and nothing else.
        let mut frame: Vec<u32> = found.frame.iter().copied().collect();
        frame.sort_unstable();
        assert_eq!(frame[..3], [1, 2, 3], "{layout}");
        assert_eq!(frame[3..], numbers, "{layout}");
    }
}

#[test]
fn objects_are_read_by_number_and_missing_ones_are_nothing() {
    for (layout, file) in layouts(&Sample::with_pages(&LABELS)) {
        let document = Document::new(file).unwrap();
        let font = document.load(4).unwrap();
        assert!(
            font.as_dict()
                .unwrap()
                .get("BaseFont")
                .unwrap()
                .is_name("Helvetica")
        );
        assert!(document.has(4), "{layout}");
        for missing in [0, 5, 9, 4_000] {
            assert!(!document.has(missing), "{layout} {missing}");
            assert_eq!(document.load(missing), Ok(Object::Null));
        }
        let pointer = Object::Reference(page_number(1) + 3);
        assert_eq!(document.resolve(&pointer), Ok(Object::Integer(37)));
    }
}

#[test]
fn a_file_that_was_saved_again_shows_its_newest_objects() {
    let file = Sample::with_pages(&LABELS).as_text();
    // Only the first two pages remain, in the other order.
    let kids = format!("[{} 0 R {} 0 R]", page_number(1), page_number(0));
    let group = format!("<< /Type /Pages /Parent 2 0 R /Kids {kids} /Count 2 >>");
    let again = saved_again(file, &[(3, &group)]);
    assert_eq!(labels(&again), ["second", "first"]);
    // And once more, with an object that was not there before.
    let group = "<< /Type /Pages /Parent 2 0 R /Kids 50 0 R /Count 1 >>";
    let kids = format!("[{} 0 R]", page_number(2));
    let twice = saved_again(again, &[(3, group), (50, &kids)]);
    assert_eq!(labels(&twice), ["third"]);
}

#[test]
fn bytes_before_the_first_line_do_not_matter() {
    for (layout, file) in layouts(&Sample::with_pages(&LABELS)) {
        let wrapped = [&b"something a mail program put in front\r\n"[..], &file].concat();
        assert_eq!(labels(&wrapped), LABELS, "{layout}");
    }
    let late = [vec![b' '; 2_000], Sample::with_pages(&LABELS).as_text()].concat();
    assert_eq!(problem(late), Some(Bad::Damaged));
}

#[test]
fn a_wrong_length_of_a_stream_is_read_around() {
    let mut sample = Sample::with_pages(&LABELS);
    // The second page keeps the length of its contents in this object.
    sample.set(page_number(1) + 3, "7");
    assert_eq!(labels(&sample.as_text()), LABELS);
    sample.set(page_number(1) + 3, "(no number)");
    assert_eq!(labels(&sample.as_streams()), LABELS);
}

#[test]
fn an_encrypted_file_is_called_locked() {
    let mut sample = Sample::with_pages(&LABELS);
    sample.trailer_extra = "/Encrypt << /Filter /Standard /V 1 /R 2 >>".to_owned();
    for (layout, file) in layouts(&sample) {
        // The hybrid layout names the key only in its stream.
        let expected = if layout == "hybrid" {
            None
        } else {
            Some(Bad::Locked)
        };
        assert_eq!(problem(file), expected, "{layout}");
    }
}

#[test]
fn what_is_no_pdf_is_called_damaged() {
    for file in [
        &b""[..],
        b"%PDF-1.7",
        b"just some words",
        b"%PDF-1.7\nstartxref\n5\n%%EOF",
    ] {
        assert_eq!(problem(file.to_vec()), Some(Bad::Damaged));
    }
}

#[test]
fn a_tree_of_pages_that_makes_no_sense_is_called_damaged() {
    let broken: [(u32, String); 6] = [
        // A group that holds itself, and one that holds its own parent.
        (3, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned()),
        (3, "<< /Type /Pages /Kids [2 0 R] /Count 1 >>".to_owned()),
        // The same page twice.
        (3, format!("<< /Kids [{0} 0 R {0} 0 R] >>", page_number(0))),
        // Children that are no pointers, a group that is none, no pages.
        (3, "<< /Type /Pages /Kids [<< /Type /Page >>] >>".to_owned()),
        (2, "[1 2 3]".to_owned()),
        (3, "<< /Type /Pages /Kids [] /Count 0 >>".to_owned()),
    ];
    for (number, text) in broken {
        let mut sample = Sample::with_pages(&LABELS);
        sample.set(number, &text);
        assert_eq!(problem(sample.as_text()), Some(Bad::Damaged), "{text}");
        assert_eq!(problem(sample.as_streams()), Some(Bad::Damaged), "{text}");
    }
    let mut sample = Sample::with_pages(&LABELS);
    sample.set(1, "<< /Type /Catalog >>");
    assert_eq!(problem(sample.as_text()), Some(Bad::Damaged));
}

#[test]
fn groups_nested_too_deep_are_called_damaged() {
    let mut sample = Sample::with_pages(&LABELS);
    let first = 100;
    let depth = PDF_MAX_DEPTH as u32 + 2;
    sample.set(3, &format!("<< /Type /Pages /Kids [{first} 0 R] >>"));
    for level in 0..depth {
        let below = if level + 1 == depth {
            page_number(0)
        } else {
            first + level + 1
        };
        sample.set(
            first + level,
            &format!("<< /Type /Pages /Kids [{below} 0 R] >>"),
        );
    }
    assert_eq!(problem(sample.as_text()), Some(Bad::Damaged));
}

#[test]
fn a_table_that_points_in_circles_is_called_damaged() {
    let file = Sample::with_pages(&LABELS).as_text();
    let text = String::from_utf8_lossy(&file).into_owned();
    let table = text.rfind("xref\n0 ").unwrap();
    // Saved again with a pointer to the older table that is its own.
    let again = saved_again(file, &[]);
    let looped = String::from_utf8_lossy(&again).replace(
        &format!("/Prev {table}"),
        &format!("/Prev {}", again.len() - 50),
    );
    let _ = problem(looped.clone().into_bytes());
    let own = looped.rfind("xref\ntrailer").unwrap();
    let looped = looped.replace(
        &format!("/Prev {}", again.len() - 50),
        &format!("/Prev {own}"),
    );
    assert_eq!(problem(looped.into_bytes()), Some(Bad::Damaged));
}

/// Loads everything a file holds, the way a copy of its pages would.
fn read_everything(file: Vec<u8>) {
    let Ok(document) = Document::new(file) else {
        return;
    };
    let _ = pages::read(&document);
    for number in 0..80 {
        if let Ok(object) = document.load(number) {
            let _ = document.resolve(&object);
        }
    }
}

#[test]
fn a_cut_off_file_is_damaged_and_never_a_crash() {
    for (layout, file) in layouts(&Sample::with_pages(&LABELS)) {
        for length in 0..file.len() {
            read_everything(file[..length].to_vec());
        }
        // Without its second half there is no table to start from.
        let cut = file[..file.len() / 2].to_vec();
        assert_eq!(problem(cut), Some(Bad::Damaged), "{layout}");
    }
}

#[test]
fn a_file_with_any_byte_changed_is_never_a_crash() {
    for (_, file) in layouts(&Sample::with_pages(&LABELS)) {
        for at in 0..file.len() {
            for change in [0x01, 0xFF] {
                let mut broken = file.clone();
                broken[at] ^= change;
                read_everything(broken);
            }
        }
    }
}
