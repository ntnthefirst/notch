//! The page in every state, and every control by what it asks for.

use super::*;
use crate::dev::offscreen::Offscreen;
use crate::dev::sample::State as Sample;
use crate::pages::Input;
use crate::pages::Wheel;
use crate::pages::scenes::World;
use crate::pages::scenes::bench::Bench;
use crate::pages::scenes::review::{self, review};
use crate::strings::Lang;

fn usual(lang: Lang) -> World {
    World::quiet(lang).with_mail(Sample::Full)
}

fn empty(lang: Lang) -> World {
    World::quiet(lang).with_mail(Sample::Empty)
}

fn busy(lang: Lang) -> World {
    World::quiet(lang).with_mail(Sample::Busy)
}

fn refused(lang: Lang) -> World {
    World::quiet(lang).with_mail(Sample::Failing)
}

fn loading(lang: Lang) -> World {
    World::quiet(lang).with_mail(Sample::Waiting)
}

fn closed(lang: Lang) -> World {
    let mut world = usual(lang);
    world.mail.as_mut().unwrap().open = None;
    world
}

fn offline(lang: Lang) -> World {
    let mut world = closed(lang);
    world.mail.as_mut().unwrap().state = State::Failed(Failure::Unreachable);
    world
}

fn coming(lang: Lang) -> World {
    let mut world = usual(lang);
    world.mail.as_mut().unwrap().open.as_mut().unwrap().1 = None;
    world
}

fn accounts(lang: Lang) -> World {
    let mut world = usual(lang);
    world.mail.as_mut().unwrap().account = Some("robin@example.com".to_owned());
    world
}

const STATES: &[review::State] = &[
    ("usual", usual),
    ("closed", closed),
    ("accounts", accounts),
    ("long", busy),
    ("empty", empty),
    ("loading", loading),
    ("refused", refused),
    ("offline", offline),
    ("coming", coming),
];

#[test]
fn nothing_overlaps_or_sticks_out_in_any_state() {
    review(PageId::Mail, STATES);
}

fn open(offscreen: &Offscreen, world: World) -> Bench<'_> {
    Bench::open(offscreen, world, PageId::Mail)
}

fn keys(bench: &Bench<'_>) -> Vec<MailKey> {
    let mail = bench.world.mail.as_ref().unwrap();
    mail.messages.iter().map(|one| one.key).collect()
}

#[test]
fn a_message_opens_and_is_marked_as_read_only_by_its_button() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, usual(Lang::Nl));
    let keys = keys(&bench);
    let asks = |effect| [Effect::Mail(effect)];
    assert_eq!(
        bench.click(row_id(keys[1])),
        asks(MailEffect::Open(keys[1]))
    );
    assert_eq!(bench.click(reader::SEEN), asks(MailEffect::Seen(keys[0])));
    assert_eq!(bench.click(reader::WEB), asks(MailEffect::Web(keys[0])));
}

#[test]
fn a_link_opens_only_when_it_is_pressed() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, usual(Lang::Nl));
    let mail = bench.world.mail.as_ref().unwrap();
    let (_, Some(body)) = mail.open.clone().unwrap() else {
        panic!("nothing is open");
    };
    let is_link = |piece: &Piece| matches!(piece, Piece::Link { .. });
    let at = body.pieces.iter().position(is_link).unwrap();
    for _ in 0..4 {
        if !bench.has(reader::piece_id(at)) {
            bench.key(Key::Space);
            bench.settle();
        }
    }
    let area = bench.element(MAIL.child("text")).rect;
    bench.act(Input::Wheel(Wheel {
        at: area.center(),
        dx: 0,
        dy: -240,
    }));
    bench.settle();
    let clicked = bench.click(reader::piece_id(at));
    let [Effect::OpenLink(link)] = &clicked[..] else {
        panic!("{clicked:?}");
    };
    assert_eq!(link.as_str(), "https://example.com/zeewind/teksten");
}

#[test]
fn what_went_wrong_can_be_tried_again_or_set_right() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, offline(Lang::Nl));
    assert_eq!(bench.click(AGAIN), [Effect::Mail(MailEffect::Again)]);
    // The same password would only be refused once more.
    let mut bench = open(&offscreen, refused(Lang::Nl));
    assert!(!bench.has(AGAIN));
    assert_eq!(bench.click(SETTINGS), [Effect::ShowSettings]);
}

#[test]
fn a_long_message_scrolls_and_another_one_starts_at_its_top() {
    let offscreen = Offscreen::new().unwrap();
    let mut bench = open(&offscreen, busy(Lang::Nl));
    let subject = MAIL.child("subject");
    let top = bench.element(subject).rect.top();
    let area = bench.element(MAIL.child("text")).rect;
    bench.act(Input::Wheel(Wheel {
        at: area.center(),
        dx: 0,
        dy: -120,
    }));
    bench.settle();
    assert!(!bench.has(subject) || bench.element(subject).rect.top() < top);
    let keys = keys(&bench);
    bench.world.mail.as_mut().unwrap().open.as_mut().unwrap().0 = keys[1];
    bench.settle();
    assert_eq!(bench.element(subject).rect.top(), top);
    assert!(!bench.draw().animating);
}

#[test]
fn the_age_of_a_message_is_said_as_short_as_it_can_be() {
    let world = usual(Lang::Nl);
    world.lend(1.0, |cx| {
        let now = cx.wall.instant();
        let of = |minutes: i64| {
            let ago = crate::calendar::date::Span::minutes(-minutes);
            list::age(now.plus(ago), cx)
        };
        assert_eq!(of(0), "nu");
        assert_eq!(of(-5), "nu");
        assert_eq!(of(12), "12 min");
        assert_eq!(of(94), "09:10");
        // Yesterday and last week, from a Tuesday.
        assert_eq!(of(24 * 60), "ma");
        assert!(of(20 * 24 * 60).contains("okt"));
    });
}
