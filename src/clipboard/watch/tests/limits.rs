use super::*;
use crate::clipboard::item::RichFormat;

/// The sum the two stores must always agree on: every picture the
/// history names is kept, and no other.
fn pictures_match_items(watch: &Watch) -> bool {
    let named: Vec<Image> = watch
        .history()
        .items()
        .iter()
        .filter_map(|item| match item.content() {
            Content::Image(image) => Some(*image),
            _ => None,
        })
        .collect();
    let every_one_kept = named
        .iter()
        .all(|image| watch.pictures().get(image.pixels).map(<[u8]>::len) == Some(image.byte_len));
    every_one_kept && named.len() == watch.pictures().len()
}

#[test]
fn a_text_larger_than_one_item_is_skipped() {
    let (mut watch, mut port) = (small(), FakePort::default());
    let outcome = copy(&mut watch, &mut port, Clip::text(&"x".repeat(401)));
    assert_eq!(outcome, Outcome::TooLarge);
    assert!(watch.history().is_empty());
    recorded(copy(&mut watch, &mut port, Clip::text(&"x".repeat(400))));
}

#[test]
fn what_the_port_calls_too_large_is_skipped() {
    let (mut watch, mut port) = (small(), FakePort::default());
    for clip in [
        Clip::text("x"),
        Clip::files(&[r"C:\a"]),
        Clip::picture(picture(1, 10)),
    ] {
        let clip = Clip {
            read_error: Some(ReadError::TooLarge),
            ..clip
        };
        assert_eq!(copy(&mut watch, &mut port, clip), Outcome::TooLarge);
    }
    let clip = Clip {
        develop_error: Some(ReadError::TooLarge),
        ..Clip::picture(picture(2, 10))
    };
    assert_eq!(copy(&mut watch, &mut port, clip), Outcome::TooLarge);
    assert!(watch.history().is_empty());
    assert!(watch.pictures().is_empty());
}

#[test]
fn formatting_that_does_not_fit_is_left_out_largest_first() {
    let (mut watch, mut port) = (small(), FakePort::default());
    let clip = Clip::text(&"x".repeat(100))
        .with_rich(RichFormat::Html, &[b'h'; 350])
        .with_rich(RichFormat::Rtf, &[b'r'; 250]);
    let id = recorded(copy(&mut watch, &mut port, clip));
    let Some(Content::Text(text)) = watch.history().get(id).map(Item::content) else {
        panic!("not a text");
    };
    let kept: Vec<RichFormat> = text.rich.iter().map(|rich| rich.format).collect();
    assert_eq!(kept, [RichFormat::Rtf]);
    assert_eq!(text.plain.len(), 100);
}

#[test]
fn text_is_kept_without_formatting_when_none_of_it_fits() {
    let (mut watch, mut port) = (small(), FakePort::default());
    let clip = Clip::text(&"x".repeat(390))
        .with_rich(RichFormat::Html, &[b'h'; 50])
        .with_rich(RichFormat::Rtf, &[b'r'; 20])
        .with_rich(RichFormat::Rtf, &[]);
    let id = recorded(copy(&mut watch, &mut port, clip));
    assert_eq!(watch.history().get(id).map(Item::byte_size), Some(390));
}

#[test]
fn a_picture_file_larger_than_one_item_is_skipped_and_not_stored() {
    let (mut watch, mut port) = (small(), FakePort::default());
    let outcome = copy(&mut watch, &mut port, Clip::picture(picture(1, 401)));
    assert_eq!(outcome, Outcome::TooLarge);
    assert!(watch.pictures().is_empty());
    recorded(copy(&mut watch, &mut port, Clip::picture(picture(1, 400))));
    assert!(pictures_match_items(&watch));
}

#[test]
fn a_picture_with_too_many_pixels_is_skipped() {
    let (mut watch, mut port) = (Watch::default(), FakePort::default());
    let huge = Picture {
        width: 7680,
        height: 2161,
        ..picture(1, 10)
    };
    assert_eq!(
        copy(&mut watch, &mut port, Clip::picture(huge)),
        Outcome::TooLarge
    );
    let endless = Picture {
        width: u32::MAX,
        height: u32::MAX,
        ..picture(2, 10)
    };
    assert_eq!(
        copy(&mut watch, &mut port, Clip::picture(endless)),
        Outcome::TooLarge
    );
    let largest = Picture {
        width: 7680,
        height: 2160,
        ..picture(3, 10)
    };
    recorded(copy(&mut watch, &mut port, Clip::picture(largest)));
    assert_eq!(watch.pictures().len(), 1);
}

#[test]
fn paths_that_take_more_than_one_item_are_skipped() {
    let (mut watch, mut port) = (small(), FakePort::default());
    let long = format!(r"C:\{}", "map\\".repeat(100));
    let outcome = copy(&mut watch, &mut port, Clip::files(&[&long]));
    assert_eq!(outcome, Outcome::TooLarge);
    assert!(watch.history().is_empty());
}

#[test]
fn a_picture_leaves_with_the_item_that_made_room() {
    let (mut watch, mut port) = (small(), FakePort::default());
    for fingerprint in 1..=4 {
        recorded(copy(
            &mut watch,
            &mut port,
            Clip::picture(picture(fingerprint, 300)),
        ));
    }
    // Only three items fit: the fourth pushed out the first, and its
    // picture went along.
    assert_eq!(watch.history().len(), 3);
    assert_eq!(watch.pictures().get(PixelHandle(1)), None);
    assert_eq!(watch.pictures().byte_size(), 900);
    assert!(pictures_match_items(&watch));

    for text in ["a", "b", "c"] {
        recorded(copy(&mut watch, &mut port, Clip::text(text)));
    }
    assert!(watch.pictures().is_empty());
    assert!(pictures_match_items(&watch));
}

#[test]
fn deleting_and_clearing_free_the_pictures() {
    let (mut watch, mut port) = (Watch::default(), FakePort::default());
    let een = recorded(copy(&mut watch, &mut port, Clip::picture(picture(1, 100))));
    let twee = recorded(copy(&mut watch, &mut port, Clip::picture(picture(2, 100))));
    recorded(copy(&mut watch, &mut port, Clip::picture(picture(3, 100))));
    recorded(copy(&mut watch, &mut port, Clip::text("tekst")));

    assert!(watch.delete(een));
    assert!(!watch.delete(een));
    assert_eq!(watch.pictures().get(PixelHandle(1)), None);
    assert_eq!(watch.pictures().len(), 2);

    assert!(watch.set_pinned(twee, true));
    watch.clear();
    assert_eq!(watch.history().len(), 1);
    assert_eq!(watch.pictures().len(), 1);
    assert!(watch.pictures().get(PixelHandle(2)).is_some());
    assert!(pictures_match_items(&watch));

    assert!(watch.set_pinned(twee, false));
    watch.clear();
    assert!(watch.history().is_empty());
    assert!(watch.pictures().is_empty());
}

#[test]
fn pictures_and_items_agree_after_any_run_of_copies() {
    let (mut watch, mut port) = (small(), FakePort::default());
    let mut seed = 0x9e37_u32;
    for round in 0..200_u64 {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        let pick = u64::from(seed >> 16);
        let clip = match pick % 4 {
            0 => Clip::text(&format!("tekst {}", pick % 7)),
            1 => Clip::files(&[&format!(r"C:\map\{}.txt", pick % 5)]),
            _ => Clip::picture(picture(pick % 6, 50 + (pick % 9) as usize * 50)),
        };
        copy(&mut watch, &mut port, clip);
        if pick % 11 == 0 {
            let oldest = watch.history().items().last().map(Item::id);
            if let Some(id) = oldest {
                watch.delete(id);
            }
        }
        assert!(pictures_match_items(&watch), "round {round}");
        assert!(watch.history().byte_size() <= 1_000, "round {round}");
        assert!(!port.is_open(), "round {round}");
    }
}
