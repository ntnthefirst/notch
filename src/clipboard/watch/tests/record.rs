use super::*;
use crate::clipboard::item::{Kind, RichFormat};

#[test]
fn a_copied_text_is_read_once_and_kept() {
    let (mut watch, mut port) = (Watch::default(), FakePort::default());
    port.copy(Clip::text("hallo").from_app("notepad.exe"));
    let outcome = watch.on_change(&mut port, at(42));
    let id = recorded(outcome);
    assert_eq!(outcome, Outcome::Recorded { id, known: false });

    let item = watch.history().get(id).unwrap();
    assert_eq!(item.text(), Some("hallo"));
    assert_eq!(item.source_app(), Some("notepad.exe"));
    assert_eq!(item.copied_at(), at(42));
    assert_eq!(
        port.take_events(),
        [
            Event::Opened,
            Event::Glanced,
            Event::ReadText,
            Event::Closed
        ]
    );
    assert!(!port.is_open());
}

#[test]
fn formatted_text_keeps_its_formatting() {
    let (mut watch, mut port) = (Watch::default(), FakePort::default());
    let clip = Clip::text("vet")
        .with_rich(RichFormat::Html, b"<b>vet</b>")
        .with_rich(RichFormat::Rtf, b"{\\rtf1 \\b vet}");
    let id = recorded(copy(&mut watch, &mut port, clip));
    let item = watch.history().get(id).unwrap();
    assert_eq!(item.byte_size(), 3 + 10 + 14);
    let Content::Text(text) = item.content() else {
        panic!("not a text: {item:?}");
    };
    let formats: Vec<RichFormat> = text.rich.iter().map(|rich| rich.format).collect();
    assert_eq!(formats, [RichFormat::Html, RichFormat::Rtf]);
}

#[test]
fn copied_files_are_kept_as_files() {
    let (mut watch, mut port) = (Watch::default(), FakePort::default());
    let clip = Clip::files(&[r"C:\werk\verslag.pdf", r"C:\werk\cijfers.xlsx"]);
    let id = recorded(copy(&mut watch, &mut port, clip));
    let item = watch.history().get(id).unwrap();
    assert_eq!(item.kind(), Kind::Files);
    assert_eq!(item.label(), "verslag.pdf, cijfers.xlsx");
    assert_eq!(
        port.take_events(),
        [
            Event::Opened,
            Event::Glanced,
            Event::ReadFiles,
            Event::Closed
        ]
    );
}

#[test]
fn a_copied_picture_is_kept_compressed_under_its_fingerprint() {
    let (mut watch, mut port) = (Watch::default(), FakePort::default());
    let id = recorded(copy(
        &mut watch,
        &mut port,
        Clip::picture(picture(0xabcd, 500)),
    ));
    let expected = Image {
        width: 4,
        height: 3,
        pixels: PixelHandle(0xabcd),
        byte_len: 500,
    };
    let item = watch.history().get(id).unwrap();
    assert_eq!(item.content(), &Content::Image(expected));
    assert_eq!(
        watch.pictures().get(PixelHandle(0xabcd)),
        Some(&picture(0xabcd, 500).png[..])
    );
    // The clipboard is closed before the picture is developed: no other
    // program waits for that.
    assert_eq!(
        port.take_events(),
        [
            Event::Opened,
            Event::Glanced,
            Event::ReadPicture,
            Event::Closed,
            Event::Developed
        ]
    );
}

#[test]
fn a_change_that_is_reported_twice_is_read_once() {
    let (mut watch, mut port) = (Watch::default(), FakePort::default());
    recorded(copy(&mut watch, &mut port, Clip::text("een")));
    port.take_events();
    assert_eq!(watch.on_change(&mut port, at(101)), Outcome::Seen);
    assert_eq!(watch.on_change(&mut port, at(102)), Outcome::Seen);
    // Not even opened.
    assert!(port.take_events().is_empty());
    assert_eq!(watch.history().len(), 1);
    assert_eq!(watch.history().items()[0].copied_at(), at(100));
}

#[test]
fn the_same_text_copied_again_is_one_item_at_the_front() {
    let (mut watch, mut port) = (Watch::default(), FakePort::default());
    let first = recorded(copy(&mut watch, &mut port, Clip::text("een")));
    recorded(copy(&mut watch, &mut port, Clip::text("twee")));
    let again = copy(&mut watch, &mut port, Clip::text("een"));
    assert_eq!(
        again,
        Outcome::Recorded {
            id: first,
            known: true
        }
    );
    assert_eq!(texts(&watch), ["een", "twee"]);
}

#[test]
fn the_same_picture_copied_again_is_one_item_and_one_picture() {
    let (mut watch, mut port) = (Watch::default(), FakePort::default());
    let first = recorded(copy(&mut watch, &mut port, Clip::picture(picture(7, 300))));
    // The same pixels, packed by another program into a smaller file.
    let again = copy(&mut watch, &mut port, Clip::picture(picture(7, 200)));
    assert_eq!(
        again,
        Outcome::Recorded {
            id: first,
            known: true
        }
    );
    assert_eq!(watch.history().len(), 1);
    assert_eq!(watch.pictures().len(), 1);
    assert_eq!(watch.pictures().byte_size(), 200);
    assert_eq!(watch.history().byte_size(), 200);
}

#[test]
fn files_stand_for_a_copy_that_also_holds_text_and_a_picture() {
    let (mut watch, mut port) = (Watch::default(), FakePort::default());
    let clip = Clip {
        text: Some(r"C:\a.txt".to_owned()),
        picture: Some(picture(1, 10)),
        ..Clip::files(&[r"C:\a.txt"])
    };
    let id = recorded(copy(&mut watch, &mut port, clip));
    assert_eq!(watch.history().get(id).map(Item::kind), Some(Kind::Files));
    let events = port.take_events();
    assert!(!events.contains(&Event::ReadText) && !events.contains(&Event::ReadPicture));
}

#[test]
fn text_stands_for_a_copy_that_also_holds_a_picture() {
    let (mut watch, mut port) = (Watch::default(), FakePort::default());
    let clip = Clip {
        picture: Some(picture(1, 10)),
        ..Clip::text("12\t34")
    };
    let id = recorded(copy(&mut watch, &mut port, clip));
    assert_eq!(watch.history().get(id).and_then(Item::text), Some("12\t34"));
    assert!(watch.pictures().is_empty());
    assert!(!port.take_events().contains(&Event::ReadPicture));
}

#[test]
fn a_blank_text_beside_a_picture_leaves_the_picture() {
    let (mut watch, mut port) = (Watch::default(), FakePort::default());
    let clip = Clip {
        picture: Some(picture(5, 10)),
        ..Clip::text(" \r\n")
    };
    let id = recorded(copy(&mut watch, &mut port, clip));
    assert_eq!(watch.history().get(id).map(Item::kind), Some(Kind::Image));
}

#[test]
fn an_empty_or_blank_clipboard_gives_nothing() {
    let (mut watch, mut port) = (Watch::default(), FakePort::default());
    for clip in [
        Clip::default(),
        Clip::text(""),
        Clip::text(" \t\r\n\u{a0}"),
        Clip::files(&[]),
        Clip::picture(Picture {
            width: 0,
            ..picture(3, 10)
        }),
    ] {
        assert_eq!(copy(&mut watch, &mut port, clip), Outcome::Nothing);
    }
    assert!(watch.history().is_empty());
    assert!(watch.pictures().is_empty());
}

#[test]
fn a_busy_clipboard_keeps_nothing_and_can_be_tried_again() {
    let (mut watch, mut port) = (Watch::default(), FakePort::default());
    port.hold_busy(1);
    let busy = copy(&mut watch, &mut port, Clip::text("later"));
    assert_eq!(busy, Outcome::Failed(ReadError::Busy));
    assert!(watch.history().is_empty());
    assert_eq!(port.take_events(), [Event::Busy]);

    // The same report, answered again: the change was not written off.
    recorded(watch.on_change(&mut port, at(101)));
    assert_eq!(texts(&watch), ["later"]);
}

#[test]
fn formats_that_cannot_be_told_keep_nothing_and_read_nothing() {
    let (mut watch, mut port) = (Watch::default(), FakePort::default());
    let clip = Clip {
        glance_error: Some(ReadError::Failed(5)),
        ..Clip::text("misschien geheim")
    };
    let outcome = copy(&mut watch, &mut port, clip);
    assert_eq!(outcome, Outcome::Failed(ReadError::Failed(5)));
    assert_eq!(port.take_events(), LOOK_ONLY);
    assert!(watch.history().is_empty());
    // Nothing is known about this change, so it is not written off.
    assert_eq!(
        watch.on_change(&mut port, at(101)),
        Outcome::Failed(ReadError::Failed(5))
    );
}

#[test]
fn content_that_cannot_be_read_keeps_nothing_and_is_not_tried_again() {
    let (mut watch, mut port) = (Watch::default(), FakePort::default());
    let clip = Clip {
        read_error: Some(ReadError::Failed(6)),
        ..Clip::text("x")
    };
    let outcome = copy(&mut watch, &mut port, clip);
    assert_eq!(outcome, Outcome::Failed(ReadError::Failed(6)));
    assert!(!port.is_open());
    assert_eq!(watch.on_change(&mut port, at(101)), Outcome::Seen);
    assert!(watch.history().is_empty());
}

#[test]
fn a_picture_that_cannot_be_developed_keeps_nothing() {
    let (mut watch, mut port) = (Watch::default(), FakePort::default());
    let clip = Clip {
        develop_error: Some(ReadError::Unreadable),
        ..Clip::picture(picture(9, 10))
    };
    let outcome = copy(&mut watch, &mut port, clip);
    assert_eq!(outcome, Outcome::Failed(ReadError::Unreadable));
    assert!(watch.history().is_empty());
    assert!(watch.pictures().is_empty());
}

#[test]
fn without_a_number_from_windows_every_report_gets_a_look() {
    let (mut watch, mut port) = (Watch::default(), FakePort::default());
    port.hide_sequence();
    let first = recorded(copy(&mut watch, &mut port, Clip::text("een")));
    port.take_events();
    let again = watch.on_change(&mut port, at(101));
    assert_eq!(
        again,
        Outcome::Recorded {
            id: first,
            known: true
        }
    );
    assert_eq!(watch.history().len(), 1);
}

#[test]
fn nothing_is_read_before_the_first_report() {
    let (watch, port) = (Watch::default(), FakePort::default());
    port.copy(Clip::text("stond er al"));
    assert!(watch.history().is_empty());
    assert!(port.take_events().is_empty());
}

#[test]
fn debug_output_never_shows_content() {
    let (mut watch, mut port) = (Watch::default(), FakePort::default());
    let outcome = copy(
        &mut watch,
        &mut port,
        Clip::text("geheim-wachtwoord").from_app("kladblok.exe"),
    );
    recorded(copy(&mut watch, &mut port, Clip::picture(picture(1, 9))));
    let shown = format!("{watch:?} {outcome:?}");
    assert!(!shown.contains("geheim"), "{shown}");
    assert!(shown.contains("Store(1 pictures)"), "{shown}");
}
