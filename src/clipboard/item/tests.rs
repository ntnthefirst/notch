use super::*;
use std::time::Duration;

fn capture(content: Content) -> Capture {
    Capture {
        content,
        copied_at: SystemTime::UNIX_EPOCH + Duration::from_secs(1_000),
        source_app: Some("Kladblok".to_owned()),
    }
}

fn item(content: Content) -> Item {
    Item::new(ItemId(1), capture(content))
}

fn image(handle: u64) -> Content {
    Content::Image(Image {
        width: 640,
        height: 480,
        pixels: PixelHandle(handle),
        byte_len: 640 * 480 * 4,
    })
}

fn files(paths: &[&str]) -> Content {
    Content::Files(paths.iter().map(PathBuf::from).collect())
}

#[test]
fn a_new_item_keeps_what_the_capture_said() {
    let item = item(Content::text("hallo"));
    assert_eq!(item.id(), ItemId(1));
    assert_eq!(item.text(), Some("hallo"));
    assert_eq!(item.source_app(), Some("Kladblok"));
    assert_eq!(
        item.copied_at(),
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_000)
    );
    assert!(!item.is_pinned());
}

#[test]
fn the_kind_follows_the_content() {
    assert_eq!(item(Content::text("hallo wereld")).kind(), Kind::Text);
    assert_eq!(
        item(Content::text("https://example.com")).kind(),
        Kind::Link
    );
    assert_eq!(item(Content::text("#ff8800")).kind(), Kind::Colour);
    assert_eq!(item(image(7)).kind(), Kind::Image);
    assert_eq!(item(files(&[r"C:\a.txt"])).kind(), Kind::Files);
}

#[test]
fn text_is_kept_exactly_as_copied() {
    let text = "  twee regels\r\n\tmet witruimte \u{1f600}\n";
    assert_eq!(item(Content::text(text)).text(), Some(text));
    assert_eq!(item(Content::text(text)).label(), text);
}

#[test]
fn the_size_counts_text_formatting_pixels_and_paths() {
    assert_eq!(Content::text("h\u{e9}").byte_size(), 3);
    let rich = Content::Text(CopiedText {
        plain: "abc".to_owned(),
        rich: vec![
            RichText {
                format: RichFormat::Html,
                data: vec![0; 100],
            },
            RichText {
                format: RichFormat::Rtf,
                data: vec![0; 50],
            },
        ],
    });
    assert_eq!(rich.byte_size(), 153);
    assert_eq!(image(1).byte_size(), 640 * 480 * 4);
    assert_eq!(files(&["ab", "cde"]).byte_size(), 5);
}

#[test]
fn empty_content_is_blank() {
    for blank in ["", " ", "\r\n\t", "\u{a0}\u{2003}"] {
        assert!(Content::text(blank).is_blank(), "{blank:?}");
    }
    assert!(!Content::text(" a ").is_blank());
    assert!(files(&[]).is_blank());
    assert!(!files(&["a"]).is_blank());
    let flat = Content::Image(Image {
        width: 0,
        height: 480,
        pixels: PixelHandle(1),
        byte_len: 0,
    });
    assert!(flat.is_blank());
    assert!(!image(1).is_blank());
}

#[test]
fn the_same_words_are_the_same_content_whatever_the_formatting() {
    let plain = Content::text("abc");
    let formatted = Content::Text(CopiedText {
        plain: "abc".to_owned(),
        rich: vec![RichText {
            format: RichFormat::Html,
            data: b"<b>abc</b>".to_vec(),
        }],
    });
    assert!(plain.same_as(&formatted));
    assert!(!plain.same_as(&Content::text("abc ")));
    assert!(!plain.same_as(&Content::text("ABC")));
}

#[test]
fn text_that_only_looks_the_same_is_not_the_same() {
    // One "é" in one code point, the other in two.
    let composed = Content::text("\u{e9}");
    let decomposed = Content::text("e\u{301}");
    assert!(!composed.same_as(&decomposed));
}

#[test]
fn pictures_and_files_compare_by_handle_and_by_paths() {
    assert!(image(1).same_as(&image(1)));
    assert!(!image(1).same_as(&image(2)));
    assert!(files(&["a", "b"]).same_as(&files(&["a", "b"])));
    assert!(!files(&["a", "b"]).same_as(&files(&["b", "a"])));
    assert!(!files(&["a"]).same_as(&Content::text("a")));
}

#[test]
fn files_are_labelled_by_their_names() {
    let item = item(files(&[
        r"C:\Users\jan\Documents\verslag.pdf",
        "D:\\foto's\\zomer \u{2600}.png",
    ]));
    assert_eq!(item.label(), "verslag.pdf, zomer \u{2600}.png");
    assert_eq!(item.text(), None);
}

#[test]
fn a_drive_is_labelled_by_its_whole_path() {
    assert_eq!(item(files(&[r"C:\"])).label(), r"C:\");
}

#[test]
fn a_picture_has_no_label() {
    assert_eq!(item(image(3)).label(), "");
}

#[test]
fn refreshing_keeps_the_name_and_the_pin() {
    let mut item = item(Content::text("abc"));
    item.set_pinned(true);
    item.refresh(Capture {
        content: Content::text("abc"),
        copied_at: SystemTime::UNIX_EPOCH + Duration::from_secs(2_000),
        source_app: None,
    });
    assert_eq!(item.id(), ItemId(1));
    assert!(item.is_pinned());
    assert_eq!(item.source_app(), None);
    assert_eq!(
        item.copied_at(),
        SystemTime::UNIX_EPOCH + Duration::from_secs(2_000)
    );
}

#[test]
fn debug_output_never_shows_content() {
    let secret = "geheim-wachtwoord";
    let text = item(Content::text(secret));
    let shown = format!(
        "{text:?} {:?} {:?}",
        text.content(),
        capture(Content::text(secret))
    );
    assert!(!shown.contains("geheim"), "{shown}");
    assert!(!shown.contains("Kladblok"), "{shown}");
    assert!(shown.contains("17 bytes"), "{shown}");

    let paths = item(files(&[r"C:\geheim\plan.docx"]));
    let shown = format!("{paths:?}");
    assert!(
        !shown.contains("geheim") && !shown.contains("plan"),
        "{shown}"
    );
}
