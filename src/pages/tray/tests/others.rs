//! The view of a conversion and the view of a phone.

use super::*;
use crate::pages::tray::{conversion, phone};

#[test]
fn a_choice_starts_the_conversion() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, View::Convert, State::Full);
    for target in tray(&bench).convert.targets.clone() {
        let id = conversion::choice_id(target);
        assert_eq!(only(bench.click(id)), TrayEffect::Convert(target));
    }
    assert_eq!(
        only(bench.click(conversion::BACK)),
        TrayEffect::Show(View::Shelf)
    );
}

#[test]
fn a_running_conversion_can_only_be_cancelled() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, View::Convert, State::Waiting);
    assert!(bench.has(conversion::BAR));
    assert!(!bench.has(conversion::BACK));
    assert_eq!(only(bench.click(conversion::CANCEL)), TrayEffect::Cancel);
}

#[test]
fn a_failed_conversion_says_why_and_offers_the_choice_again() {
    let offscreen = Offscreen::new().unwrap();
    let bench = open(&offscreen, View::Convert, State::Failing);
    let reason = bench.name(conversion::NOTE);
    assert_eq!(reason, Text::ConvertPdfDamaged.get(Lang::Nl));
    let first = tray(&bench).convert.targets[0];
    assert!(bench.has(conversion::choice_id(first)));
}

#[test]
fn what_was_made_can_be_opened_kept_and_found() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, View::Convert, State::Busy);
    let made = tray(&bench).convert.made().to_vec();
    let tile = conversion::made_id(0);
    assert!(bench.click(tile).is_empty(), "one click may be a drag");
    bench.world.wait(1.0);
    assert_eq!(
        only(twice(&mut bench, tile)),
        TrayEffect::Open(made[0].clone())
    );
    assert_eq!(only(bench.click(conversion::KEEP)), TrayEffect::KeepMade);
    assert_eq!(
        only(bench.click(conversion::FOLDER)),
        TrayEffect::Open(made[0].parent().unwrap().to_owned())
    );
}

#[test]
fn the_code_never_stands_without_the_word_about_encryption() {
    let offscreen = Offscreen::new().unwrap();
    for text in review::TEXTS {
        let mut bench = open(&offscreen, View::Phone, State::Full);
        bench.host.set_text_scale(text);
        bench.settle();
        assert!(bench.has(phone::QR));
        let warning = bench.element(phone::WARNING);
        assert_eq!(warning.visible, warning.rect, "{text}");
        let sentence = Text::PhoneNotEncrypted.get(Lang::Nl);
        assert_eq!(bench.name(phone::WARNING), sentence);
    }
}

#[test]
fn sharing_stops_and_starts_again_on_a_click() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, View::Phone, State::Full);
    assert_eq!(bench.name(phone::STOP), Text::PhoneStop.get(Lang::Nl));
    assert_eq!(
        only(bench.click(phone::STOP)),
        TrayEffect::Show(View::Shelf)
    );
    let mut bench = open(&offscreen, View::Phone, State::Failing);
    assert!(!bench.has(phone::QR));
    assert_eq!(bench.name(phone::STOP), Text::TrayBack.get(Lang::Nl));
    assert_eq!(only(bench.click(phone::AGAIN)), TrayEffect::ShareAgain);
}

#[test]
fn a_received_file_opens_on_the_second_click() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, View::Phone, State::Full);
    let row = phone::received_id(0);
    assert!(bench.click(row).is_empty());
    bench.world.wait(1.0);
    assert!(matches!(only(twice(&mut bench, row)), TrayEffect::Open(_)));
}
